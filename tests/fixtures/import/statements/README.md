# Statement fixtures

Synthetic bank statements for FEAT-IMPORT-BANK. Every name, amount, account number and
reference is invented; none comes from a real bank.

- `not-a-statement/`: files that must be refused with `import.not_a_statement`: a PDF, an
  ocash book, a CAMT.052 report, a CAMT.053 version ocash doesn't read (001.14) and a
  CSV file.
- `twelve/`: the same twelve lines in OFX 1.x (Windows-1252), OFX 2.x, QFX and
  CAMT.053 (versions 02, 08 and 13).
