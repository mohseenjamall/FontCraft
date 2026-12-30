Third-party licenses

This section lists licenses FontCraft must distribute to ship its dependencies.

unrar (crates.io: unrar 0.5.8)

FontCraft extracts rar archives with the unrar crate, a wrapper around the UnRAR
library by Alexander L. Roshal (rarlab.com). The UnRAR license requires the
following paragraph to be included in the license or documentation of the
resulting package:

   2. UnRAR source code may be used in any software to handle
      RAR archives without limitations free of charge, but cannot be
      used to develop RAR (WinRAR) compatible archiver and to
      re-create RAR compression algorithm, which is proprietary.
      Distribution of modified UnRAR source code in separate form
      or as a part of other software is permitted, provided that
      full text of this paragraph, starting from "UnRAR source code"
      words, is included in license, or in documentation if license
      is not available, and in source code comments of resulting package.

The remaining UnRAR license terms are in the unrar-sys crate's
vendor/unrar/license.txt (copyright Alexander L. Roshal).

## Cairo (test file only)

`assets/test/cairo-marks.ttf` holds only the letters of "أهلاً" from Cairo and is used by one test. It is not part of the
program. Copyright 2009 The Cairo Project Authors (https://github.com/Gue3bara/Cairo), SIL Open Font
License 1.1: https://openfontlicense.org
