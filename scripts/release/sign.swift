#!/usr/bin/swift
// Local release signing. Private keys never enter the repository; passphrases travel only over stdin.
import Foundation
import Darwin
import Security
let fm = FileManager.default
let root = fm.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/OpenGodAI Release Signing")
try fm.createDirectory(at: root, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
let service = "ai.opengod.freevpn.release-signing"
let query: [String: Any] = [kSecClass as String:kSecClassGenericPassword,kSecAttrService as String:service,kSecAttrAccount as String:"release-key"]
var lookup = query
lookup[kSecReturnData as String] = true
var item: CFTypeRef?
let status = SecItemCopyMatching(lookup as CFDictionary, &item)
let secret: Data
if status == errSecSuccess, let data = item as? Data { secret = data }
else if status == errSecItemNotFound {
    // Never regenerate a passphrase if a private key already exists.
    if fm.fileExists(atPath: root.appendingPathComponent("gnupg/private-keys-v1.d").path) || fm.fileExists(atPath:root.appendingPathComponent("windows-key.pem").path) { fatalError("Signing keys exist but their Keychain passphrase is missing") }
    var bytes = [UInt8](repeating: 0, count: 48)
    guard SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes) == errSecSuccess else { fatalError("Secure random unavailable") }
    secret = Data(Data(bytes).base64EncodedString().utf8)
    var add = query; add[kSecValueData as String] = secret; add[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
    guard SecItemAdd(add as CFDictionary, nil) == errSecSuccess else { fatalError("Cannot protect signing passphrase") }
} else { fatalError("Keychain unavailable: \(status)") }
@discardableResult func run(_ executable:String,_ args:[String], password:Bool = false) throws -> Data {
    let p = Process(); p.executableURL = URL(fileURLWithPath:executable); p.arguments = args
    let output = Pipe(); p.standardOutput = output
    let input = Pipe(); p.standardInput = input
    try p.run()
    if password { input.fileHandleForWriting.write(secret); input.fileHandleForWriting.write(Data([10])) }
    try input.fileHandleForWriting.close()
    let data = output.fileHandleForReading.readDataToEndOfFile(); p.waitUntilExit()
    guard p.terminationStatus == 0 else { throw NSError(domain:"ReleaseSigning",code:Int(p.terminationStatus)) }
    return data
}
let home = root.appendingPathComponent("gnupg").path
try fm.createDirectory(atPath:home,withIntermediateDirectories:true,attributes:[.posixPermissions:0o700])
let base = ["--homedir",home,"--batch","--no-tty"]
let gpg = "/opt/homebrew/bin/gpg"
func keys() throws -> String { String(decoding:try run(gpg,base+["--with-colons","--list-secret-keys"]),as:UTF8.self) }
if !(try keys()).contains("sec:") {
    try run(gpg,base+["--pinentry-mode","loopback","--passphrase-fd","0","--quick-generate-key","OpenGodAI FreeVPN Release Signing <OpenGodAI@gmail.com>","ed25519","sign","2y"],password:true)
}
let fingerprint = try keys().split(separator:"\n").first(where:{$0.hasPrefix("fpr:")})!.split(separator:":",omittingEmptySubsequences:false)[9]
// Refresh the public contact while preserving the existing signing key and fingerprint.
if CommandLine.arguments.count == 2 && CommandLine.arguments[1] == "setup" {
    let identity = "OpenGodAI FreeVPN Release Signing <OpenGodAI@gmail.com>"
    if !(try keys()).contains("OpenGodAI@gmail.com") {
        try run(gpg,base+["--pinentry-mode","loopback","--passphrase-fd","0","--quick-add-uid",String(fingerprint),identity],password:true)
    }
    try run(gpg,base+["--pinentry-mode","loopback","--passphrase-fd","0","--quick-set-primary-uid",String(fingerprint),identity],password:true)
}
let publicKey = root.appendingPathComponent("release-key.asc")
try run(gpg,base+["--armor","--export",String(fingerprint)]).write(to:publicKey,options:.atomic)
let cert = root.appendingPathComponent("windows-certificate.pem").path
let privateKey = root.appendingPathComponent("windows-key.pem").path
if !fm.fileExists(atPath:privateKey) {
    try run("/opt/homebrew/bin/openssl",["req","-new","-x509","-newkey","rsa:3072","-sha256","-days","730","-keyout",privateKey,"-out",cert,"-passout","stdin","-subj","/CN=OpenGodAI FreeVPN Local Release Signing/O=OpenGodAI","-addext","keyUsage=critical,digitalSignature","-addext","extendedKeyUsage=codeSigning","-addext","basicConstraints=critical,CA:FALSE"],password:true)
    try fm.setAttributes([.posixPermissions:0o600],ofItemAtPath:privateKey)
}
let args = CommandLine.arguments
if args.count == 4 && args[1] == "windows" {
    let temporary = args[3] + "." + UUID().uuidString + ".exe"
    try run("/opt/homebrew/bin/osslsigncode",["sign","-certs",cert,"-key",privateKey,"-readpass","-","-h","sha256","-n","OpenGodAI FreeVPN","-in",args[2],"-out",temporary],password:true)
    let verification = try run("/opt/homebrew/bin/osslsigncode",["verify","-CAfile",cert,"-in",temporary])
    print(String(decoding: verification, as: UTF8.self))
    guard rename(temporary, args[3]) == 0 else { fatalError("Cannot activate signed installer") }
} else if args.count == 3 && args[1] == "rpm" {
    // Unlock the encrypted signing key through Keychain/stdin, never by exporting it.
    let warmSignature = root.appendingPathComponent("rpm-unlock-" + UUID().uuidString + ".sig")
    defer { try? fm.removeItem(at: warmSignature) }
    try run(gpg,base+["--yes","--pinentry-mode","loopback","--passphrase-fd","0","--local-user",String(fingerprint),"--output",warmSignature.path,"--detach-sign",args[2]],password:true)
    let signResult = try run("/opt/homebrew/bin/rpmsign",["--define","__gpg /opt/homebrew/bin/gpg","--define","_gpg_path " + home,"--define","_gpg_sign_cmd_extra_args --batch --pinentry-mode loopback","--key-id",String(fingerprint),"--addsign",args[2]])
    print(String(decoding:signResult,as:UTF8.self))
    let publicDb = root.appendingPathComponent("rpm-public-db").path
    try fm.createDirectory(atPath:publicDb,withIntermediateDirectories:true,attributes:[.posixPermissions:0o700])
    try run("/opt/homebrew/bin/rpm",["--dbpath",publicDb,"--import",publicKey.path])
    let verification = try run("/opt/homebrew/bin/rpm",["--dbpath",publicDb,"--checksig","--verbose",args[2]])
    print(String(decoding:verification,as:UTF8.self))

} else if args.count == 3 && args[1] == "manifest" {
    try run(gpg,base+["--yes","--pinentry-mode","loopback","--passphrase-fd","0","--local-user",String(fingerprint),"--armor","--detach-sign",args[2]],password:true)
    try run(gpg,base+["--verify",args[2]+".asc",args[2]])
} else if args.count != 2 || args[1] != "setup" { fatalError("Usage: sign.swift setup | windows input output | rpm package | manifest path") }
print("Release signing fingerprint: \(fingerprint)")
print("Public verification files: \(publicKey.path), \(cert)")
