#!/usr/bin/env perl
use strict;
use warnings;
use FindBin;
use lib "$FindBin::Bin/lib";
use BuildToolchain;
use File::Path qw(make_path remove_tree);
use File::Copy qw(copy);
use Cwd        qw(abs_path);
my $root = abs_path("$FindBin::Bin/..");
chdir $root or die "Cannot enter project: $!";
BuildToolchain::pin($root);
sub run { system(@_) == 0 or die "Build command failed: @_\n"; }
run(
    'cargo',                  'build',
    '--locked',               '-p',
    'ai-free-vpn-ui',         '--target',
    'wasm32-unknown-unknown', '--release'
);
make_path('dist');
my $bindgen = $ENV{WASM_BINDGEN} // "$ENV{HOME}/.cargo/bin/wasm-bindgen";
run( $bindgen, 'target/wasm32-unknown-unknown/release/ai_free_vpn_ui.wasm',
    '--target', 'web', '--out-dir', 'dist', '--no-typescript' );

for my $file (
    qw(index.html app.css terminal.css mobile.css navigation.css product.css brand-falcon.png brand-dove.png brand-dove-balanced.png brand-dove-transparent.png bootstrap.js)
  )
{
    copy( "web/$file", "dist/$file" ) or die "Copy $file: $!";
}
make_path("dist/fonts");
for my $file (qw(Figtree.ttf OFL-Figtree.txt)) {
    copy( "web/fonts/$file", "dist/fonts/$file" ) or die "Copy font $file: $!";
}
print "Rust WebAssembly UI built.\n";
remove_tree('dist/flags');
make_path('dist/flags');
for my $file ( glob('web/flags/*.svg'), 'web/flags/SOURCE' ) {
    my ($name) = $file =~ m{([^/]+)$};
    copy( $file, "dist/flags/$name" ) or die "Copy flag: $!";
}
