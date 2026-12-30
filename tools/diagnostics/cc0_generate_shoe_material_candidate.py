"""Source-only footwear material modification, same physical shoe atlas/UV."""
from pathlib import Path
import hashlib,json,io
from PIL import Image,ImageDraw
import numpy as np
from road_v2_geometry import _load_glb
D=Path('target/driver-redesign-20261229/official-base-human-cc0');O=D/'textile-aramid-matte-candidate';O.mkdir(exist_ok=True)
sha=lambda x:hashlib.sha256(x).hexdigest()
src=D/'single-178-clothed-official-revised-v9.glb';assert sha(src.read_bytes())=='6c505106016803bd5c8a074efa955703ea82213ef24bf35683671632ca5a1240'
g,b=_load_glb(src);p=g['materials'][4]['pbrMetallicRoughness'];im=g['images'][g['textures'][p['baseColorTexture']['index']]['source']];v=g['bufferViews'][im['bufferView']];raw=b[v.get('byteOffset',0):v.get('byteOffset',0)+v['byteLength']]
assert sha(raw)==sha((D/'cc0-shoe-upper-original-color.png').read_bytes())
a=np.array(Image.open(io.BytesIO(raw)).convert('RGB'),float)
# Retain exact original stripe, stitch and lace texel pattern. Smooth grayscale
# tone curve (not painted new geometric seams); separate original red accents.
accent=(a[:,:,0]-a[:,:,1]>25)&(a[:,:,0]>70)
Y=a.mean(2);tone=np.interp(Y,[0,40,48,59,66,76,100,118,255],[0,48,61,82,90,99,130,150,255])
out=tone[:,:,None]+(a-Y[:,:,None])*.55
out[accent]=a[accent]*np.array([1.33,1.18,1.13])
out=np.rint(np.clip(out,0,255)).astype('uint8')
new=O/'Boot_Suede_MatteCandidate_color.png';Image.fromarray(out).save(new)
stats=lambda q:dict(mean=q.mean(0).tolist(),std=q.std(0).tolist(),pct_max_le16=100*float(np.mean(q.max(1)<=16)))
ref=Image.open(D/'runtime-cc0-final-overlap1532/m3_feet.png').convert('RGB');pix=np.array(ref)
rois=[]
for poly in [[(550,300),(700,270),(730,295),(683,434),(653,470),(590,462),(558,405)],[(965,472),(1049,444),(1068,479),(1047,533),(1007,544),(981,526)]]:
 mask=Image.new('L',ref.size);ImageDraw.Draw(mask).polygon(poly,fill=255);q=pix[np.array(mask)>0]
 rois.append(dict(pixels=len(q),polygon=poly,**stats(q),pct_max_le5=100*float(np.mean(q.max(1)<=5)),pct_exact_zero=100*float(np.mean(q.max(1)==0))))
# Alternative off-white upper with the same atlas panel, seam and lace positions.
# Smooth tone curve keeps suede microvariation; lace/stitch marks remain darker.
wt=np.interp(Y,[0,40,48,55,60,65,76,90,118,255],[0,62,94,174,205,215,203,140,88,88])
white=wt[:,:,None]+np.array([2,1,-2])+(a-Y[:,:,None])*.25
white[accent]=a[accent]*np.array([1.58,1.15,1.08])
white=np.rint(np.clip(white,0,255)).astype('uint8')
wp=O/'Boot_Suede_WhiteCandidate_color.png';Image.fromarray(white).save(wp)
oldrub=g['materials'][5]['pbrMetallicRoughness']['baseColorFactor'];newrub=[.050,.053,.057,1]
proof=dict(source_glb_sha256=sha(src.read_bytes()),original_texture=im['name'],original_sha256=sha(raw),candidate_texture=new.name,candidate_sha256=sha(new.read_bytes()),white_texture=wp.name,white_sha256=sha(wp.read_bytes()),white=stats(white.reshape(-1,3)),white_linear_rubber=[.038,.040,.043,1],original=stats(a.reshape(-1,3)),candidate=stats(out.reshape(-1,3)),accent_texel_fraction=float(accent.mean()),previous_accent=stats(a[accent]),new_accent=stats(out[accent]),native_foot_roi=rois,roi_limitation='Small manual shoe-interior regions in native screenshot, not full exact segmentation; predominantly shadowed left ROI and partially lit right differ strongly. Cannot treat ambient darkness as source color.',materials={'4':{'name':'Boot_Suede','parameter_name':'BaseColorTexture','original_texture_path_suffix':'cc0-shoe-upper-original-color','roughness':p['roughnessFactor'],'metallic':p['metallicFactor']},'5':{'name':'Boot_Rubber','parameter_name':'BaseColorFactor','old_linear_factor':oldrub,'new_linear_factor':newrub,'roughness':g['materials'][5]['pbrMetallicRoughness']['roughnessFactor'],'metallic':0}},references=['https://gb.alpinestars.com//products/sp-v3-shoes-fia','https://www.alpinestars.com/products/supetech-shoes-fia-sfi-gray-fluo-yellow?variant=40699982413882','https://www.sparco-official.com/media/wysiwyg/SPARCO_Official_Catalogo2024_ENG.pdf#page=37'],note='Source original shoe upper already charcoal, black native appearance mainly strongly directional cockpit shadows. Candidate fabric muted mid-gray, original red accents and lace atlas masks retained, rubber dark gray matte; actual reference colors are not metrology. No new geometry, branding, UV or fit changes.')
(O/'shoe-material-candidate-proof.json').write_text(json.dumps(proof,indent=2),'utf-8')
panel=Image.new('RGB',(1536,560),(28,28,28));draw=ImageDraw.Draw(panel)
for i,(label,arr) in enumerate([('CURRENT UPPER',a.astype('uint8')),('CHARCOAL CANDIDATE',out),('OFF-WHITE CANDIDATE',white)]):
 draw.text((i*512+8,8),label,fill='white');panel.paste(Image.fromarray(arr).resize((504,504),Image.Resampling.LANCZOS),(i*512+4,32))
panel.save(O/'source-shoe-material-ab.png')
print(json.dumps(proof,indent=2))
