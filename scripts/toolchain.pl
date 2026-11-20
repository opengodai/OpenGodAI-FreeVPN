#!/usr/bin/env perl
use strict;
use warnings;
use FindBin;
use lib "$FindBin::Bin/lib";
use BuildToolchain;
print BuildToolchain::channel("$FindBin::Bin/.."), "\n";
