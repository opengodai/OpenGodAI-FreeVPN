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

# The approved dove and its black launcher tiles. Updating them requires reviewing these pins.
my %approved = (
    'web/brand-dove-transparent.png' =>
      '5573725c77adda6263d8cd62cafaac4db4fb00e0946760db1afcf399c2cd92d7',
    'src-tauri/icons/icon.ico' =>
      'a91c432b37229aacf883ab96aa6d7894b423051f01f8ef526b1385414e94e09b',
    'src-tauri/icons/icon.icns' =>
      'c60b2f5c0d3661c3333fbfaa80386b20eea9a804b3b578d113aa3f2276431105',
    'src-tauri/icons/icon.png' =>
      '59da2d669122eef3515fa83b5314bfc8f5a88a4b87ee2271f022809c1d70631d',
    'src-tauri/icons/32x32.png' =>
      '8c8329b584d3fe89d4629885aae7e6b8a8867e239ed3fe4b031ab87c1daf9058',
    'src-tauri/icons/128x128.png' =>
      '4039b3393e226d966fb4a5d449f042225376f9266d718e1526fdf3d2867da96e',
    'src-tauri/icons/128x128@2x.png' =>
      '57fce83a43638e9a1a8287b5736d5778238dd7317e15eeefe3f195a0010f70cb',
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
