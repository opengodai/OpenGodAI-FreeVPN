package BuildToolchain;
use strict;
use warnings;
sub channel {
    my ($root)=@_;
    open my $file,'<',"$root/rust-toolchain.toml" or die "Cannot read Rust toolchain: $!\n";
    local $/; my $text=<$file>;
    $text =~ /^channel\s*=\s*"(\d+\.\d+\.\d+)"\s*$/m or die "Rust toolchain must pin an exact stable version\n";
    return $1;
}
sub pin { my $version=channel(@_); $ENV{RUSTUP_TOOLCHAIN}=$version; return $version; }
1;
