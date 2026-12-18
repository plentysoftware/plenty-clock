# Finds a node whose text or content-desc contains WORD in a uiautomator dump; prints "x y" of its centre.
import re, sys, xml.etree.ElementTree as ET
word = sys.argv[2].lower()
try:
    root = ET.parse(sys.argv[1]).getroot()
except Exception:
    sys.exit(1)
for n in root.iter('node'):
    t = (n.get('text') or '') + ' ' + (n.get('content-desc') or '')
    if word in t.lower():
        a, b, c, d = map(int, re.findall(r'\d+', n.get('bounds')))
        print((a + c) // 2, (b + d) // 2)
        sys.exit(0)
sys.exit(1)
