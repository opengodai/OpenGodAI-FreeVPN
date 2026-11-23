#!/usr/bin/env perl
use strict;
use warnings;
use JSON::PP qw(encode_json);
my $exe = '/Applications/OpenGodAI FreeVPN.app/Contents/MacOS/ai-free-vpn';
die "Install the application first\n" unless -f $exe;
my $quoted = $exe;
$quoted =~ s/'/'\\''/g;
my $shell = "'$quoted' --install-system-helper $<";
my $script =
  'do shell script ' . encode_json($shell) . ' with administrator privileges';
system( '/usr/bin/osascript', '-e', $script ) == 0
  or die "System helper installation failed\n";
print "Installed restricted system helper\n";
