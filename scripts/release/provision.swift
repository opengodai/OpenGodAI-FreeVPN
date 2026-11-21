#!/usr/bin/swift
// Provision local, protected developer identities. No secrets enter Git or arguments.
import Foundation
import Security
import CryptoKit
import Darwin
let fm=FileManager.default
let root=fm.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/OpenGodAI Release Signing")
let android=root.appendingPathComponent("android")
try fm.createDirectory(at:android,withIntermediateDirectories:true,attributes:[.posixPermissions:0o700])
let service="ai.opengod.freevpn.android-signing"
func fail(_ message:String)->Never { fputs(message+"\n",stderr);exit(1) }
func secret(_ account:String,create:Bool)throws->String {
 let query:[String:Any]=[kSecClass as String:kSecClassGenericPassword,kSecAttrService as String:service,kSecAttrAccount as String:account]
 var get=query;get[kSecReturnData as String]=true;var item:CFTypeRef?
 let status=SecItemCopyMatching(get as CFDictionary,&item)
 if status==errSecSuccess,let data=item as? Data,let text=String(data:data,encoding:.utf8){return text}
 guard status==errSecItemNotFound && create else{fail("Signing secret unavailable in Keychain (\(account), status \(status))")}
 var bytes=[UInt8](repeating:0,count:48);guard SecRandomCopyBytes(kSecRandomDefault,bytes.count,&bytes)==errSecSuccess else{fail("Secure randomness unavailable")}
 let text=Data(bytes).base64EncodedString();var add=query;add[kSecValueData as String]=Data(text.utf8);add[kSecAttrAccessible as String]=kSecAttrAccessibleWhenUnlockedThisDeviceOnly
 guard SecItemAdd(add as CFDictionary,nil)==errSecSuccess else{fail("Cannot protect signing secret")};return text
}
@discardableResult func run(_ executable:String,_ args:[String],env:[String:String]=[:])throws->Data {
 let p=Process();p.executableURL=URL(fileURLWithPath:executable);p.arguments=args;p.environment=ProcessInfo.processInfo.environment.merging(env){_,new in new}
 let out=Pipe(),err=Pipe();p.standardOutput=out;p.standardError=err;try p.run();let data=out.fileHandleForReading.readDataToEndOfFile();let diagnostic=err.fileHandleForReading.readDataToEndOfFile();p.waitUntilExit()
 guard p.terminationStatus==0 else{let text=String(decoding:diagnostic,as:UTF8.self);fail("Signing command failed: \(URL(fileURLWithPath:executable).lastPathComponent) (\(p.terminationStatus)): \(text)")};return data
}
let java=ProcessInfo.processInfo.environment["JAVA_HOME"] ?? "/private/tmp/ai-free-vpn-android-toolchain/jdk-27.0.1.0.2+1/Contents/Home"
let keytool=java+"/bin/keytool"
let release=android.appendingPathComponent("release.p12").path
let releasePass=try secret("release-password",create:!fm.fileExists(atPath:release))
let env=["JAVA_HOME":java,"OG_RELEASE_PASSWORD":releasePass]
if !fm.fileExists(atPath:release){
 try run(keytool,["-genkeypair","-keystore",release,"-storetype","PKCS12","-alias","opengodai-release","-keyalg","RSA","-keysize","3072","-sigalg","SHA256withRSA","-validity","10000","-dname","CN=OpenGodAI, EMAILADDRESS=OpenGodAI@gmail.com","-storepass:env","OG_RELEASE_PASSWORD","-keypass:env","OG_RELEASE_PASSWORD"],env:env)
}
try fm.setAttributes([.posixPermissions:0o600],ofItemAtPath:release)
var fingerprints:[String:String]=[:]
for (label,path,alias,password) in [("release",release,"opengodai-release","OG_RELEASE_PASSWORD")]{let der=try run(keytool,["-exportcert","-keystore",path,"-alias",alias,"-storepass:env",password],env:env);let fingerprint=SHA256.hash(data:der).map{String(format:"%02x",$0)}.joined();fingerprints[label]=fingerprint
 let base64=der.base64EncodedString();var lines=["-----BEGIN CERTIFICATE-----"];var offset=base64.startIndex;while offset<base64.endIndex{let next=base64.index(offset,offsetBy:64,limitedBy:base64.endIndex) ?? base64.endIndex;lines.append(String(base64[offset..<next]));offset=next};lines.append("-----END CERTIFICATE-----");try (lines.joined(separator:"\n")+"\n").write(toFile:android.appendingPathComponent(label+".pem").path,atomically:true,encoding:.utf8)
}
// Prepare an Apple CSR with a permanent non-exportable Keychain key, not a fake Developer ID certificate.
func der(_ tag:UInt8,_ body:Data)->Data {var result=Data([tag]);if body.count<128{result.append(UInt8(body.count))}else{var n=body.count;var bytes=[UInt8]();while n>0{bytes.insert(UInt8(n&255),at:0);n >>= 8};result.append(0x80|UInt8(bytes.count));result.append(contentsOf:bytes)};result.append(body);return result}
func seq(_ values:Data...)->Data {der(0x30,values.reduce(Data(),+))}
func oid(_ bytes:[UInt8])->Data{der(0x06,Data(bytes))}
let tag=Data("ai.opengod.freevpn.developer-id.v1".utf8)
let keyQuery:[String:Any]=[kSecClass as String:kSecClassKey,kSecAttrApplicationTag as String:tag,kSecAttrKeyType as String:kSecAttrKeyTypeRSA,kSecReturnRef as String:true]
var reference:CFTypeRef?;let lookup=SecItemCopyMatching(keyQuery as CFDictionary,&reference);var error:Unmanaged<CFError>?
let key:SecKey
if lookup==errSecSuccess{key=reference as! SecKey}else if lookup==errSecItemNotFound {
 let attrs:[String:Any]=[kSecAttrKeyType as String:kSecAttrKeyTypeRSA,kSecAttrKeySizeInBits as String:2048,kSecPrivateKeyAttrs as String:[kSecAttrIsPermanent as String:true,kSecAttrApplicationTag as String:tag,kSecAttrLabel as String:"OpenGodAI Developer ID request",kSecAttrIsExtractable as String:false]]
 guard let created=SecKeyCreateRandomKey(attrs as CFDictionary,&error)else{fail("Cannot create Apple request key: \(String(describing:error))")};key=created
}else{fail("Apple request key unavailable (\(lookup))")}
guard let publicKey=SecKeyCopyPublicKey(key),let publicBytes=SecKeyCopyExternalRepresentation(publicKey,&error) as Data? else{fail("Cannot read public request key")}
let subject=seq(der(0x31,seq(oid([0x55,0x04,0x03]),der(0x0c,Data("OpenGodAI".utf8)))),der(0x31,seq(oid([0x2a,0x86,0x48,0x86,0xf7,0x0d,0x01,0x09,0x01]),der(0x16,Data("OpenGodAI@gmail.com".utf8)))))
let rsa=seq(oid([0x2a,0x86,0x48,0x86,0xf7,0x0d,0x01,0x01,0x01]),der(0x05,Data()))
let request=seq(der(0x02,Data([0])),subject,seq(rsa,der(0x03,Data([0])+publicBytes)),der(0xa0,Data()))
guard let signature=SecKeyCreateSignature(key,.rsaSignatureMessagePKCS1v15SHA256,request as CFData,&error) as Data?else{fail("Cannot sign Apple CSR")}
let csr=seq(request,seq(oid([0x2a,0x86,0x48,0x86,0xf7,0x0d,0x01,0x01,0x0b]),der(0x05,Data())),der(0x03,Data([0])+signature))
let csrPath=root.appendingPathComponent("developer-id.certSigningRequest").path
let pem="-----BEGIN CERTIFICATE REQUEST-----\n"+csr.base64EncodedString(options:[.lineLength64Characters,.endLineWithLineFeed])+"\n-----END CERTIFICATE REQUEST-----\n"
try pem.write(toFile:csrPath,atomically:true,encoding:.utf8)
try run("/usr/bin/openssl",["req","-in",csrPath,"-verify","-noout"])
let config:[String:Any]=["schemaVersion":1,"environment":["OPENGODAI_ANDROID_KEYSTORE":release,"OPENGODAI_ANDROID_KEY_ALIAS":"opengodai-release"],"keychainService":service,"secretAccounts":["OPENGODAI_ANDROID_STORE_PASSWORD":"release-password","OPENGODAI_ANDROID_KEY_PASSWORD":"release-password"],"androidCertificatesSHA256":fingerprints,"appleCSR":csrPath,"linuxSigning":"existing protected Ed25519 release key","windowsSigning":"existing local certificate; trusted hardware/cloud identity not provisioned"]
let configPath=root.appendingPathComponent("signing-config.json")
try JSONSerialization.data(withJSONObject:config,options:[.prettyPrinted,.sortedKeys]).write(to:configPath,options:.atomic);try fm.setAttributes([.posixPermissions:0o600],ofItemAtPath:configPath.path)
// User explicitly requested removal of this project's old release identity and lineage.
for name in ["legacy-upgrade.p12","legacy.pem","rotation.lineage"] {
 let path=android.appendingPathComponent(name)
 if fm.fileExists(atPath:path.path){try fm.removeItem(at:path)}
}
let removed=SecItemDelete([kSecClass as String:kSecClassGenericPassword,kSecAttrService as String:service,kSecAttrAccount as String:"legacy-password"] as CFDictionary)
guard removed==errSecSuccess || removed==errSecItemNotFound else{fail("Cannot remove obsolete project signing credential (\(removed))")}
print("Android release identity provisioned; obsolete project key and lineage removed.")
print("Android release SHA-256: \(fingerprints["release"]!)")
print("Apple CSR verified; it is not an issued Developer ID certificate.")
print("Local configuration: \(configPath.path)")
