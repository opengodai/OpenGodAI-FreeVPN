import com.android.apksig.ApkVerifier;
import java.io.File;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.security.cert.X509Certificate;
import java.util.HexFormat;
import java.util.List;

// Verify legacy and rotated platform ranges using the official Android verifier.
class VerifyAndroid {
    static String expected(String json, String key) {
        var pattern = java.util.regex.Pattern.compile("\"" + key + "\"\\s*:\\s*\"([a-f0-9]{64})\"");
        var matcher = pattern.matcher(json);
        if (!matcher.find()) throw new IllegalArgumentException("Expected public fingerprint missing");
        return matcher.group(1);
    }
    static void verify(File apk,int min,int max,String expected) throws Exception {
        var result = new ApkVerifier.Builder(apk).setMinCheckedPlatformVersion(min).setMaxCheckedPlatformVersion(max).build().verify();
        if (!result.isVerified()) throw new IllegalStateException("APK verification failed for API " + min + ".." + max + ": " + result.getErrors());
        List<X509Certificate> certs=result.getSignerCertificates();
        if (certs.size()!=1) throw new IllegalStateException("Unexpected independent signer count");
        String actual=HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(certs.get(0).getEncoded()));
        if (!actual.equals(expected)) throw new IllegalStateException("Signer differs for API " + min + ".." + max);
        System.out.println("Verified API " + min + ".." + max + " signer " + actual);
    }
    public static void main(String[] args) throws Exception {
        String metadata=Files.readString(new File(args[1]).toPath());
        verify(new File(args[0]),26,36,expected(metadata,"release"));
        var lineage = new ApkVerifier.Builder(new File(args[0])).build().verify().getSigningCertificateLineage();
        if (lineage != null && lineage.size() > 1) throw new IllegalStateException("Obsolete signing lineage must not be bundled");
    }
}
