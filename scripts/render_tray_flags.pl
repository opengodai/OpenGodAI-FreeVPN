#!/usr/bin/env perl
use strict;
use warnings;
use FindBin;
use Cwd qw(abs_path);
my $root = abs_path("$FindBin::Bin/..");
chdir $root or die $!;
my $resvg  = $ENV{RESVG}  // 'resvg';
my $magick = $ENV{MAGICK} // 'magick';
my @files  = glob('web/flags/*.svg');
my $cores  = `sysctl -n hw.activecpu 2>/dev/null`;
chomp $cores;
$cores = 4 unless $cores =~ /^\d+$/ && $cores > 0;
my @children;

for my $worker ( 0 .. $cores - 1 ) {
    my $pid = fork();
    die $! unless defined $pid;
    if ( !$pid ) {
        for ( my $i = $worker ; $i < @files ; $i += $cores ) {
            my $f = $files[$i];
            my ($code) = $f =~ m{/([a-z]{2})\.svg$};
            next unless $code;
            my $tmp = "native/flags/.$code-render.png";
            system( $resvg, '--width', '48', $f, $tmp ) == 0
              or die "Render $code failed";
            system(
                $magick,   $tmp,          '-gravity',
                'center',  '-background', 'none',
                '-extent', '48x48',       "native/flags/$code.png"
            ) == 0 or die "Pad $code failed";
            unlink $tmp;
        }
        exit 0;
    }
    push @children, $pid;
}
my $failed = 0;
for (@children) { waitpid( $_, 0 ); $failed = 1 if $?; }
die "Flag render failed\n" if $failed;
open my $o, '>', 'native/flags/icons.rs' or die $!;
print {$o}
"// Generated from original-proportion SVGs by scripts/render_tray_flags.pl.\n";
print {$o}
"pub(crate) fn icon(code: &str) -> Option<tauri::image::Image<'static>> {\nlet bytes: &[u8] = match code.to_ascii_lowercase().as_str() {\n";
for my $f ( glob('native/flags/*.png') ) {
    my ($code) = $f =~ m{/([a-z]{2})\.png$};
    print {$o} "\"$code\" => include_bytes!(\"$code.png\"),\n";
}
print {$o}
"_=>return None,};\nlet image=::image::load_from_memory(bytes).ok()?.into_rgba8();let(w,h)=image.dimensions();Some(tauri::image::Image::new_owned(image.into_raw(),w,h))\n}\n";
