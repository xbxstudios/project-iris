import sys
from PIL import Image
d,out,cols,scale=sys.argv[1],sys.argv[2],int(sys.argv[3]),float(sys.argv[4]); names=sys.argv[5:]
im=[Image.open(f'{d}/{n}.png').convert('RGB') for n in names]; w,h=[int(x*scale) for x in im[0].size]; rows=-(-len(im)//cols)
o=Image.new('RGB',(cols*(w+8),rows*(h+8)),(70,70,70))
for i,x in enumerate(im): o.paste(x.resize((w,h),Image.LANCZOS),((i%cols)*(w+8),(i//cols)*(h+8)))
o.save(out)
