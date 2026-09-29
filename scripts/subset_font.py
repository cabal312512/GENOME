"""Make a small, redistributable CJK fallback containing all interface glyphs."""
from pathlib import Path
from fontTools import subset
from fontTools.ttLib import TTFont
root=Path(__file__).resolve().parents[1]
text=(root/'crates/genome-app/src/locale.rs').read_text(encoding='utf-8')
text+='Δ↓×…·简体中文日本語한국어'
font=TTFont(root/'.tools/downloads/NotoSansCJKsc-Regular.otf')
options=subset.Options();options.name_IDs=['*'];options.name_legacy=True;options.name_languages=['*']
sub=subset.Subsetter(options=options);sub.populate(unicodes={ord(c) for c in text if ord(c)>127});sub.subset(font)
for record in font['name'].names:
    if record.nameID in (1,4,6): record.string='Genome UI CJK'.replace(' ','-').encode(record.getEncoding())
font.save(root/'assets/ui-cjk.otf')
print('UI fallback bytes:',(root/'assets/ui-cjk.otf').stat().st_size)
