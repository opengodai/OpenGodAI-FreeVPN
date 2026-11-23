#!/usr/bin/env perl
use strict;
use warnings;
use FindBin;
use Cwd         qw(abs_path);
use Digest::SHA qw(sha256_hex);
use JSON::PP    qw(decode_json);
my $root = abs_path("$FindBin::Bin/..");
chdir $root or die $!;

sub read_file {
    my ($path) = @_;
    open my $f, '<:raw', $path or die "Missing brand resource $path: $!\n";
    local $/;
    return <$f>;
}

# Approved existing dove assets. Updating the logo requires reviewing these pins.
my %approved = (
    'web/brand-dove-transparent.png' =>
      '5573725c77adda6263d8cd62cafaac4db4fb00e0946760db1afcf399c2cd92d7',
    'src-tauri/icons/icon.ico' =>
      'a107cee36ed3009dabbd055a5ee1f263a7559fd560bc1c519d5c086b19f5d854',
    'src-tauri/icons/icon.icns' =>
      '18d099ee3ae4ebbc4aa276517a9582291533e7d1f1042c8d70a05955ca153075',
    'src-tauri/icons/icon.png' =>
      '061a70a524da6a06534893911ba36a5eba6fffaa1c11eae18a9243c6b35c6697',
    'src-tauri/icons/32x32.png' =>
      'c29f0d9459054a3bf62f40f5c28f6790c06880bdc4c4b55f7765f6886ecee6c5',
    'src-tauri/icons/128x128.png' =>
      '0a2136cb36212e51d6d33498df2738d7e0113918931a8f863d979322852fb595',
    'src-tauri/icons/128x128@2x.png' =>
      '1869220551b0fb14036b17bf2544f366b9fb5868e48d3329f3d1f486363903e6',
);
for my $path ( sort keys %approved ) {
    die "Unreviewed brand resource: $path\n"
      unless sha256_hex( read_file($path) ) eq $approved{$path};
}
my $bundle = decode_json( read_file('src-tauri/tauri.conf.json') )->{bundle};
my %icons  = map { $_ => 1 } @{ $bundle->{icon} };
for (
    qw(icons/icon.icns icons/icon.ico icons/icon.png icons/32x32.png icons/128x128.png icons/128x128@2x.png)
  )
{
    die "Bundle icon omitted: $_\n" unless $icons{$_};
}
my $nsis = decode_json( read_file('src-tauri/tauri.windows.conf.json') )
  ->{bundle}{windows}{nsis};
for (qw(installerIcon uninstallerIcon)) {
    die "Windows $_ must use the approved dove\n"
      unless ( $nsis->{$_} // '' ) eq 'icons/icon.ico';
}
for my $host ( 'native/templates/android', 'src-tauri/gen/android' ) {
    next if $host =~ /gen/ && !-d $host;
    my $manifest = read_file("$host/app/src/main/AndroidManifest.xml");
    die "Android launcher does not use the dove: $host\n"
      unless $manifest =~ /android:icon="\@mipmap\/ai_dove"/
      && $manifest =~ /android:roundIcon="\@mipmap\/ai_dove_round"/;
    for my $density (qw(mdpi hdpi xhdpi xxhdpi xxxhdpi)) {
        for my $name (
            qw(ai_dove ai_dove_round ai_dove_foreground ai_dove_monochrome))
        {
            my $png =
              read_file("$host/app/src/main/res/mipmap-$density/$name.png");
            die "Invalid Android dove PNG\n"
              unless substr( $png, 0, 8 ) eq "\x89PNG\r\n\x1a\n";
        }
    }
    for my $api ( 26, 33 ) {
        for my $name (qw(ai_dove ai_dove_round)) {
            my $xml =
              read_file("$host/app/src/main/res/mipmap-anydpi-v$api/$name.xml");
            die "Android adaptive icon lost its dove foreground\n"
              unless $xml =~ /\@mipmap\/ai_dove_foreground/;
            die "Android themed icon missing\n"
              if $api == 33 && $xml !~ /\@mipmap\/ai_dove_monochrome/;
        }
    }
}
print
"Approved dove: desktop, installer, uninstaller and Android resources verified.\n";
