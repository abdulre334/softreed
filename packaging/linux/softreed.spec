# Made by packaging/make.py; the files are finished already.
Name: softreed
Version: %{ver}
Release: 1
Summary: One small language for programs, web apps and services
License: MIT OR Apache-2.0
Recommends: git-core
AutoReqProv: no
Requires: glibc >= 2.28
%global __strip /bin/true
%global _build_id_links none
%description
SoftReed is a statically typed, memory-safe programming language. The program reed
runs, checks, tests, formats, documents and debugs code, makes pages for the browser,
and serves web services with a database. This is a release candidate.
%install
cp -a %{tree}/. %{buildroot}/
%files
/usr/bin/reed
/usr/share/doc/softreed
