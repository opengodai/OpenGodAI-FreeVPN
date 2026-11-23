#!/usr/bin/env perl
use strict;
use warnings;
use utf8;
use JSON::PP;
use open ':std', ':encoding(UTF-8)';

# Application text only: no user profiles, credentials, URLs, or provider data.
my @locales = qw(zh-CN zh-TW en fr de nl es vi ko);
open my $f, '<:encoding(UTF-8)', 'crates/ui/src/translations.json' or die $!;
my $raw  = do { local $/; <$f> };
my $rows = JSON::PP->new->decode($raw);
my %known;
my %keys;
for my $row (@$rows) {
    die "Invalid locale entry\n"
      unless @$row == @locales && !grep { !defined($_) || !length($_) } @$row;
    die "Duplicate source key: $row->[0]\n" if $keys{ $row->[0] }++;
    $known{$_} = 1 for @$row;
    my @tokens = map { join( '|', sort(/(\{\}|\{v\})/g) ) } @$row;
    for my $i ( 1 .. $#locales ) {
        die "Template placeholders differ in $locales[$i]: $row->[0]\n"
          if $tokens[0] ne $tokens[$i];
    }
}
my @missing;
for my $path (
    glob('crates/ui/src/*.rs'),  'src-tauri/src/lib.rs',
    'src-tauri/src/importer.rs', 'src-tauri/src/application_menu.rs'
  )
{
    open my $in, '<:encoding(UTF-8)', $path or die $!;
    my $text = do { local $/; <$in> };
    while ( $text =~ /\b(?:tr|tf)\("([^"\\]*)"/g ) {
        push @missing, "$path: $1" unless $known{$1};
    }
}
die join( "\n", @missing ) . "\n" if @missing;
print scalar(@$rows)
  . " complete entries in "
  . join( ', ', @locales )
  . "; all keys and template placeholders match.\n";
