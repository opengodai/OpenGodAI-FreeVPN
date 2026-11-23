#!/usr/bin/env perl
# Formal packaging only: independently pinned upstream input -> OS-signed derivative.
use strict;
use warnings;
use JSON::PP    qw(decode_json);
use Digest::SHA qw(sha256_hex);
use FindBin;
my ( $operation, $platform, $arch, $path ) = @ARGV;
die "Usage: approved_core.pl verify|digest platform architecture executable\n"
  unless defined($path) && ( $operation eq 'verify' || $operation eq 'digest' );
open my $p, '<', "$FindBin::Bin/../../upstream/core-pins.json" or die "$!";
my $pins = decode_json( do { local $/; <$p> } );
open my $f, '<', $path or die "$!";
binmode $f;
my $d = Digest::SHA->new(256)->addfile($f)->hexdigest;

if ( $operation eq 'verify' ) {
    die "Core input is not the pinned official executable\n"
      unless $d eq ( $pins->{cores}{"$platform/$arch"} // '' );
}
else { print "$d\n"; }
