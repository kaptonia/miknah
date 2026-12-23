#!/bin/sh
# The release digest of the miknah.dossier/1 criterion (docs/miknah-dossier-v1.md s6.5):
# sha256 over the lines "<sha256 of file>  <name>\n" for the source files of
# dossier-py in this fixed order, followed by the line
# "<miknah.amendment/1 core digest>  miknah.amendment/1\n" as criterion-digest-amendment.sh prints it.  Run from
# anywhere; python3 only.  The law names the core it embeds as a backticked
# digest; this script prints nothing where the text beside it does not carry
# the upstream digest it computed.
set -e
HERE="$(cd "$(dirname "$0")" && pwd)"
DIR="$HERE/dossier-py"
LAW="$HERE/../docs/miknah-dossier-v1.md"
if [ ! -f "$LAW" ]; then
  echo "law text $LAW is not beside this script's tree" >&2
  exit 1
fi
CORE=$(sh "$HERE/criterion-digest-amendment.sh")
if ! grep -qF "\`$CORE\`" "$LAW"; then
  echo "core $CORE is not the miknah.amendment/1 core $LAW names" >&2
  exit 1
fi
LISTING=""
for f in mkd.py mkdlaw.py; do
  H=$(python3 -c "import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],'rb').read()).hexdigest())" "$DIR/$f")
  LISTING="$LISTING$H  $f
"
done
LISTING="$LISTING$CORE  miknah.amendment/1
"
printf '%s' "$LISTING" | python3 -c "import hashlib,sys; print('0x'+hashlib.sha256(sys.stdin.buffer.read()).hexdigest())"
