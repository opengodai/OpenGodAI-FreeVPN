package org.rustls.platformverifier

import android.content.Context
import android.net.http.X509TrustManagerExtensions
import android.os.Build
import java.security.KeyStore
import java.security.cert.CertPathValidator
import java.security.cert.CertPathValidatorException
import java.security.cert.CertificateException
import java.security.cert.CertificateFactory
import java.security.cert.PKIXParameters
import java.security.cert.PKIXRevocationChecker
import java.security.cert.TrustAnchor
import java.security.cert.X509Certificate
import java.util.EnumSet
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager

/** Read by the Rust crate through the names of its fields. */
internal class VerificationResult(@JvmField val code: Int, @JvmField val message: String?)

/**
 * The Java half of the Rust crate rustls-platform-verifier 0.7.1, which finds this class by its name.
 *
 * It judges a server like the HTTPS connections of any other Android app: the platform's trust
 * manager decides, and an OCSP answer counts only when the server itself delivered it. Nothing here
 * uses the network. The library published with the crate also downloads revocation lists, inside the
 * handshake and without a read timeout. A list server that stays silent then holds the connection
 * for ever, and one that cannot be reached makes a valid certificate count as revoked.
 *
 * One difference remains: transparency timestamps a server sends only in a TLS extension do not
 * reach this class, so Android 17 refuses such a server here.
 *
 * The crate compares the host name with the certificate itself.
 */
internal object CertificateVerifier {
    private const val OK = 0
    private const val UNAVAILABLE = 1
    private const val UNKNOWN_CERTIFICATE = 3
    private const val REVOKED = 4
    private const val INVALID_ENCODING = 5

    private val certificates = CertificateFactory.getInstance("X.509")

    // Without a key store of its own, the factory follows the security settings of this app.
    private val platform by lazy {
        val factory = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm())
        factory.init(null as KeyStore?)
        factory.trustManagers.filterIsInstance<X509TrustManager>().firstOrNull()?.let(::X509TrustManagerExtensions)
    }

    @JvmStatic
    @Suppress("UNUSED_PARAMETER")
    fun verifyCertificateChain(
        context: Context,
        serverName: String,
        authMethod: String,
        allowedEkus: Array<String>,
        ocspResponse: ByteArray?,
        time: Long,
        certChain: Array<ByteArray>,
    ): VerificationResult {
        val sent = try {
            certChain.map { certificates.generateCertificate(it.inputStream()) as X509Certificate }
        } catch (error: CertificateException) {
            return VerificationResult(INVALID_ENCODING, error.toString())
        }
        val trust = platform ?: return VerificationResult(UNAVAILABLE, null)
        // Also checks dates, key usage, blocked keys and, where Android asks for it, transparency.
        val chain = try {
            // Android 17 asks for transparency timestamps, and the delivered answer can carry them.
            if (Build.VERSION.SDK_INT >= 37) {
                trust.checkServerTrusted(sent.toTypedArray(), ocspResponse, null, authMethod, serverName)
            } else {
                trust.checkServerTrusted(sent.toTypedArray(), authMethod, serverName)
            }
        } catch (error: CertificateException) {
            return VerificationResult(UNKNOWN_CERTIFICATE, error.toString())
        }
        return try {
            ocspResponse?.let { checkStapled(chain, it) }
            VerificationResult(OK, null)
        } catch (error: CertPathValidatorException) {
            VerificationResult(REVOKED, error.toString())
        }
    }

    /** Checks the delivered answer the way the platform does for its own connections. */
    private fun checkStapled(chain: List<X509Certificate>, response: ByteArray) {
        val validator = CertPathValidator.getInstance("PKIX")
        val checker = validator.revocationChecker as PKIXRevocationChecker
        // Without NO_FALLBACK an answer that cannot be used would start the download of a list.
        checker.options = EnumSet.of(PKIXRevocationChecker.Option.ONLY_END_ENTITY, PKIXRevocationChecker.Option.NO_FALLBACK)
        checker.ocspResponses = mapOf(chain.first() to response)
        val parameters = PKIXParameters(setOf(TrustAnchor(chain.last(), null)))
        parameters.isRevocationEnabled = false
        parameters.addCertPathChecker(checker)
        validator.validate(certificates.generateCertPath(chain.dropLast(1)), parameters)
    }
}
