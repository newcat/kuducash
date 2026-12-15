# Statement fixtures

Synthetic bank statements for FEAT-IMPORT-BANK. Every name, amount, account number and
reference is invented; none comes from a real bank.

- `not-a-statement/`: binary files that must be refused with `import.not_a_statement`: a
  PDF and a KuduCash book. Any file that is text is a CSV file (FEAT-IMPORT-CSV 1.1).
- `csv/`: CSV files of FEAT-IMPORT-CSV: a Windows-1252 file with a preamble, a UTF-8 file
  with a BOM and quoted fields, a UTF-16 file, a PNG (binary, refused), and text files
  that are not statements but are read as CSV: a CAMT.052 report, a CAMT.053 version
  KuduCash doesn't read (001.14) and a plain list.
- `twelve/`: the same twelve lines in OFX 1.x (Windows-1252), OFX 2.x, QFX and
  CAMT.053 (versions 02, 08 and 13).
