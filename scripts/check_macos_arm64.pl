#!/usr/bin/env perl
use strict;
use warnings;
use File::Find qw(find);
my $app = shift @ARGV // die "Usage: check_macos_arm64.pl application.app\n";
die "Unexpected arguments\n" if @ARGV;

sub capture {
    open my $f, '-|', @_ or die "Cannot run $_[0]: $!\n";
    local $/;
    my $text = <$f> // '';
    close $f or die "Verification command failed: $_[0]\n";
    return $text;
}
my $plist   = "$app/Contents/Info.plist";
my $minimum = capture(
    '/usr/libexec/PlistBuddy',       '-c',
    'Print :LSMinimumSystemVersion', $plist
);
chomp $minimum;
die "macOS minimum must match the bundled core (13.0)\n"
  unless $minimum eq '13.0';
my @binaries;
find(
    {
        no_chdir => 1,
        wanted   => sub {
            return if -l $_ || !-f $_;
            open my $f, '<:raw', $_ or die "Cannot inspect bundle file: $!\n";
            read( $f, my $magic, 4 );
            close $f;
            push @binaries, $File::Find::name
              if $magic =~
/^(?:\xcf\xfa\xed\xfe|\xfe\xed\xfa\xcf|\xca\xfe\xba\xbe|\xbe\xba\xfe\xca|\xca\xfe\xba\xbf|\xbf\xba\xfe\xca)$/;
        }
    },
    $app
);
for my $required ( "$app/Contents/MacOS/ai-free-vpn",
    "$app/Contents/Resources/xray/xray" )
{
    die "Required ARM64 executable missing: $required\n"
      unless grep { $_ eq $required } @binaries;
}
for my $binary ( sort @binaries ) {
    my $arch = capture( '/usr/bin/lipo', '-archs', $binary );
    chomp $arch;
    die "Expected ARM64 only: $binary ($arch)\n" unless $arch eq 'arm64';
    my $commands = capture( '/usr/bin/otool', '-l', $binary );
    my @versions;
    while ( $commands =~
/\bcmd (LC_BUILD_VERSION|LC_VERSION_MIN_MACOSX)\n(.*?)(?=Load command|\z)/sg
      )
    {
        my ( $command, $body ) = ( $1, $2 );
        if ( $command eq 'LC_BUILD_VERSION' ) {
            die "Non-macOS binary in bundle: $binary\n"
              unless $body =~ /^\s*platform\s+(?:1|MACOS)\s*$/m;
            push @versions, $1
              if $body =~ /^\s*minos\s+(\d+(?:\.\d+){1,2})\s*$/m;
        }
        else {
            push @versions, $1
              if $body =~ /^\s*version\s+(\d+(?:\.\d+){1,2})\s*$/m;
        }
    }
    die "Missing minimum OS metadata: $binary\n" unless @versions;
    for my $version (@versions) {
        my ( $major, $minor, $patch ) = split /\./, $version;
        die "Executable exceeds macOS 13.0 minimum: $binary ($version)\n"
          if $major > 13
          || ( $major == 13 && ( $minor > 0 || ( $patch // 0 ) > 0 ) );
    }
}
print "macOS ARM64: ", scalar(@binaries),
  " Mach-O files verified; minimum macOS 13.0.\n";
