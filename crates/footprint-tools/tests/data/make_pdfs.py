# Generates the test PDFs with reportlab: python3 make_pdfs.py (writes to /tmp/pdfs; copy them here).
from reportlab.lib.pagesizes import letter
from reportlab.pdfgen import canvas
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfbase import pdfmetrics
import glob
ttf = (glob.glob('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf') or glob.glob('/usr/share/fonts/**/*.ttf', recursive=True))[0]
pdfmetrics.registerFont(TTFont('DV', ttf))

def microchip(path):
    c = canvas.Canvas(path, pagesize=letter)
    c.setFont('Helvetica', 12); c.drawString(72, 740, 'Product overview page (no table here)')
    c.drawString(72, 720, 'This device comes in an 8-lead SOIC package.')
    c.showPage()
    c.setFont('Helvetica-Bold', 11)
    c.drawString(72, 740, '8-Lead Plastic Small Outline (SN) - Narrow, 3.90 mm Body [SOIC]')
    # a fake drawing
    c.rect(100, 520, 150, 120); c.line(100, 500, 250, 500)
    c.setFont('Helvetica', 8); c.drawString(160, 490, 'D'); c.drawString(260, 580, 'E1')
    # table
    x = {'desc':300, 'sym':430, 'min':470, 'nom':510, 'max':550}
    y = 700
    c.setFont('Helvetica', 8)
    c.drawString(470, y, 'Units'); c.drawString(505, y, 'MILLIMETERS'); y -= 12
    c.drawString(300, y, 'Dimension Limits'); c.drawString(x['min'], y, 'MIN'); c.drawString(x['nom'], y, 'NOM'); c.drawString(x['max'], y, 'MAX'); y -= 12
    rows = [
      ('Number of Pins','N',None,'8',None),
      ('Pitch','e',None,'1.27 BSC',None),
      ('Overall Height','A','–','–','1.75'),
      ('Molded Package Thickness','A2','1.25','–','–'),
      ('Standoff §','A1','0.10','–','0.25'),
      ('Overall Width','E',None,'6.00 BSC',None),
      ('Molded Package Width','E1',None,'3.90 BSC',None),
      ('Overall Length','D',None,'4.90 BSC',None),
      ('Chamfer (Optional)','h','0.25','–','0.50'),
      ('Foot Length','L','0.40','–','1.27'),
      ('Footprint','L1',None,'1.04 REF',None),
      ('Foot Angle','φ','0°','–','8°'),
      ('Lead Thickness','c','0.17','–','0.25'),
      ('Lead Width','b','0.31','–','0.51'),
    ]
    for d,s,mn,nm,mx in rows:
        c.setFont('DV', 8)
        c.drawString(x['desc'], y, d); c.drawString(x['sym'], y, s)
        for k,v in (('min',mn),('nom',nm),('max',mx)):
            if v: c.drawString(x[k] - (6 if 'BSC' in v or 'REF' in v else 0), y, v)
        y -= 11
    c.setFont('Helvetica', 7); c.drawString(72, y-20, 'Notes: 1. Pin 1 visual index feature may vary. 2. § Significant characteristic.')
    c.save()

def qfn(path):
    c = canvas.Canvas(path, pagesize=letter)
    c.setFont('Helvetica-Bold', 12); c.drawString(72, 740, 'QFN32 5x5, 32-PIN, 0.5 mm PITCH')
    c.setFont('Helvetica', 9)
    y = 640
    c.drawString(140, y+14, 'MILLIMETERS'); c.drawString(300, y+14, 'INCHES')
    cols = {'dim':80, 'mm':[120,160,200], 'in':[270,310,350]}
    c.drawString(80, y, 'DIM')
    for i,h in enumerate(['MIN','NOM','MAX']):
        c.drawString(cols['mm'][i], y, h); c.drawString(cols['in'][i], y, h)
    y -= 13
    rows = [('A','0.80','0.90','1.00','0.031','0.035','0.039'),
            ('A1','0.00','0.02','0.05','0.000','0.001','0.002'),
            ('A3','0.20 REF','','','0.008 REF','',''),
            ('b','0.18','0.25','0.30','0.007','0.010','0.012'),
            ('D','5.00 BSC','','','0.197 BSC','',''),
            ('D2','3.40','3.50','3.60','0.134','0.138','0.142'),
            ('E','5.00 BSC','','','0.197 BSC','',''),
            ('E2','3.40','3.50','3.60','0.134','0.138','0.142'),
            ('e','0.50 BSC','','','0.020 BSC','',''),
            ('K','0.20','','','0.008','',''),
            ('L','0.30','0.40','0.50','0.012','0.016','0.020')]
    for r in rows:
        c.drawString(80, y, r[0])
        for i in range(3):
            v = r[1+i]
            if v:
                xx = cols['mm'][i] + (20 if 'BSC' in v or 'REF' in v else 0)
                c.drawString(xx, y, v)
            v = r[4+i]
            if v:
                xx = cols['in'][i] + (20 if 'BSC' in v or 'REF' in v else 0)
                c.drawString(xx, y, v)
        y -= 12
    c.save()
microchip('/tmp/pdfs/soic8-microchip-style.pdf'); qfn('/tmp/pdfs/qfn32-dual-unit.pdf')
