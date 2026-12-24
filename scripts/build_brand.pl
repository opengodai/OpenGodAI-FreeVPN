#!/usr/bin/env perl
use strict;
use warnings;
use FindBin;
use Cwd        qw(abs_path);
use File::Copy qw(copy);
use File::Path qw(make_path);
my $root = abs_path("$FindBin::Bin/..");
chdir $root or die $!;
my $preferred_go = "$ENV{HOME}/.local/share/toolchains/go1.27.5/bin/go";
my $go           = $ENV{GO} // ( -x $preferred_go ? $preferred_go : 'go' );
chdir "$root/tools" or die $!;

# macOS keeps a clear border around the tile; every other system fills the canvas.
for my $icon ( [ mac => .09765625, 1024 ], [ tile => 0, 1024 ],
    [ logo => 0, 512 ] )
{
    my ( $name, $margin, $size ) = @$icon;
    my $out =
      $name eq 'logo'
      ? "$root/docs/images/logo.png"
      : "$root/artifacts/brand/launcher-$name.png";
    system( $go, 'run', './cmd/launcher-icon', '-source',
        "$root/web/brand-dove-transparent.png",
        '-out', $out, '-margin', $margin, '-size', $size ) == 0
      or die "Launcher tile failed: $name\n";
}
chdir $root or die $!;
my $mac = 'artifacts/brand/mac';
for my $set ( [ tile => 'src-tauri/icons' ], [ mac => $mac ] ) {
    my ( $name, $out ) = @$set;
    system( 'cargo-tauri', 'icon', "artifacts/brand/launcher-$name.png",
        '--output', $out, '--ios-color', '#000000' ) == 0
      or die "Dove icon generation failed\n";
}
copy( "$mac/icon.icns", 'src-tauri/icons/icon.icns' ) or die "Copy icon: $!";
for my $host ( 'native/templates/android', 'src-tauri/gen/android' ) {
    next unless -d $host;
    for my $density (qw(mdpi hdpi xhdpi xxhdpi xxxhdpi)) {
        my $source = "src-tauri/gen/android/app/src/main/res/mipmap-$density";
        $source = "src-tauri/icons/android/mipmap-$density" unless -d $source;
        next unless -d $source;
        my $destination = "$host/app/src/main/res/mipmap-$density";
        make_path($destination);
        for my $name (
            qw(ic_launcher.png ic_launcher_round.png ic_launcher_foreground.png)
          )
        {
            next if "$source/$name" eq "$destination/$name";
            die "Generated Android icon missing: $source/$name\n"
              unless -f "$source/$name";
            copy( "$source/$name", "$destination/$name" )
              or die "Copy icon: $!";
        }
    }
}
print "Nine-tail dove icon set on black generated.\n";
chdir "$root/tools" or die $!;
system(
    $go, 'run', './cmd/icon', '-source', "$root/web/brand-dove-transparent.png",
    '-out',  "$root/src-tauri/icons/tray.png",
    '-size', '44', '-template'
  ) == 0
  or die "Dove template icon generation failed\n";
for my $host ( 'native/templates/android', 'src-tauri/gen/android' ) {
    next unless -d "$root/$host/app/src/main/res";
    system( $go, 'run', './cmd/android-icon', '-source',
        "$root/web/brand-dove-transparent.png",
        '-res', "$root/$host/app/src/main/res" ) == 0
      or die "Android adaptive dove packing failed\n";
    my $manifest = "$root/$host/app/src/main/AndroidManifest.xml";
    open my $in, '<', $manifest or die $!;
    local $/;
    my $xml = <$in>;
    close $in;
    $xml =~
s{android:icon="\@mipmap/(?:ic_launcher|ai_dove)"}{android:icon="\@mipmap/ai_dove"};
    $xml =~
      s{android:roundIcon="[^"]*"}{android:roundIcon="\@mipmap/ai_dove_round"};
    $xml =~
s{android:icon="\@mipmap/ai_dove"}{android:icon="\@mipmap/ai_dove" android:roundIcon="\@mipmap/ai_dove_round"}
      unless $xml =~ /android:roundIcon=/;
    open my $out, '>', $manifest or die $!;
    print {$out} $xml;
    close $out;
}
system( $go, 'run', './cmd/android-icon', '-source',
    "$root/web/brand-dove-transparent.png",
    '-notification-res', "$root/native/android/res" ) == 0
  or die "Android notification dove packing failed\n";
