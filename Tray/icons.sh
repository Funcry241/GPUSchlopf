set -eu
i=100
mkdir -p icons
: >tray.rc
for pair in 'a7b2c1 596373' '35f478 038239' '359aff 1446bd' 'ffda34 d87d00' 'ff4444 ae070a';do
 set -- $pair
 sed "s/FARBE/#$1/g;s/RAND/#$2/g" krake.svg >icons/$i.svg
 inkscape icons/$i.svg -w 256 -h 256 -o icons/$i.png >/dev/null
 magick icons/$i.png -background none -define icon:auto-resize=256,64,48,32,24,20,16 icons/$i.ico
 echo "$i ICON \"icons/$i.ico\"" >>tray.rc
 i=$((i+1))
done
