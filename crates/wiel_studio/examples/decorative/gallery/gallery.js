'use strict';
// All numbers and crop rectangles are pinned to the three existing published examples.
// No API, network fetch, game runtime, or generated imagery.
const assets = {
  vase: {
    kind:'01 / Ceramic', name:'Antique Ceramic Vase 01', credit:'James Ray Cock', dir:'antique-ceramic-vase-01', file:'antique-ceramic-vase-01.glb', source:'antique_ceramic_vase_01',
    image:[1580,1252], triangles:[9408,2352], bytes:[1163568,364816], iou:0.995755, scale:'25.5 × 44.0 × 25.5 cm',
    ref:'9,408 triangles · 2K', opt:'2,352 triangles · 1K', observation:'Floral pattern continuity, rim smoothness and fine glaze/crackle detail.', limitation:'The economy version uses the original 1K maps; fine crackle detail and rim smoothness are reduced compared with the 2K source.',
    alt:'Published original, medium and economy ceramic vase native six-view comparisons.',
    views:[{label:'Front',ref:[24,146,251,251],opt:[800,720,251,251]},{label:'Side',ref:[527,146,251,251],opt:[1303,720,251,251]},{label:'Top',ref:[275,398,251,251],opt:[1051,972,251,251]}]
  },
  stool: {
    kind:'02 / Timber', name:'Wooden Stool 02', credit:'Kuutti Siitonen', dir:'wooden-stool-02', file:'wooden-stool-02-q95.glb', source:'wooden_stool_02',
    image:[1270,868], triangles:[11146,2786], bytes:[2653736,1597120], iou:0.99574421, scale:'26.5 × 18.2 × 18.3 cm',
    ref:'11,146 triangles · 1K', opt:'2,786 triangles · Q95 4:4:4', observation:'Age marks along the seat and legs, braces, and overall silhouette.', limitation:'The selected 1K maps are explicitly lossy Q95 4:4:4 JPEG re-encodes. Original maps remain available via the source pins. This is a miniature footstool, not a full-size seat.',
    alt:'Published matched native details for original footstool, economy original maps, and economy Q95.',
    views:[{label:'Oblique',ref:[43,150,346,321],opt:[879,150,346,321]},{label:'End view',ref:[80,539,271,314],opt:[916,539,271,314]}]
  },
  bust: {
    kind:'03 / Stone', name:'Marble Bust 01', credit:'Rico Cilliers', dir:'marble-bust-01', file:'marble-bust-medium-1k.glb', source:'marble_bust_01',
    image:[1560,1140], triangles:[17456,8728], bytes:[2022356,697524], iou:0.9990416707129459, scale:'27.2 × 51.5 × 30.0 cm',
    ref:'17,456 triangles · 2K', opt:'8,728 triangles · 1K', observation:'Expression at the eyes and lips, ear detail, hair carving and profile.', limitation:'The medium 1K tier was selected because the 75% triangle reduction alternatives visibly degraded facial detail. Some fine definition is still lost relative to the 2K reference.',
    alt:'Published native six-view comparison for source marble bust and medium derivative, with enlarged front and profile.',
    views:[{label:'Front detail',ref:[43,663,275,456],opt:[819,663,275,456]},{label:'Profile detail',ref:[368,663,349,456],opt:[1144,663,349,456]},{label:'Full front',ref:[18,147,249,249],opt:[794,147,249,249]}]
  }
};
const el = id => document.getElementById(id);
const formatInt = n => n.toLocaleString('en-US');
const formatSize = n => n >= 1000000 ? `${(n/1000000).toFixed(2)} MB` : `${Math.round(n/1000)} KB`;
let current = assets.vase;
let currentKey = 'vase';
let viewIndex = 0;
const zoom = el('zoom'), panX = el('pan-x'), panY = el('pan-y');
function announce(message) { el('status').textContent = message; }
function setBox(id, rect) {
  const factor = Number(zoom.value), [x,y,w,h] = rect, W=w/factor, H=h/factor;
  const left=x+(w-W)*Number(panX.value)/100, top=y+(h-H)*Number(panY.value)/100;
  el(id).setAttribute('viewBox',`${left} ${top} ${W} ${H}`);
  const clip=el(id==='ref-crop'?'ref-clip-rect':'opt-clip-rect');
  clip.setAttribute('x',left);clip.setAttribute('y',top);clip.setAttribute('width',W);clip.setAttribute('height',H);
}
function renderInspection() {
  const view=current.views[viewIndex];
  setBox('ref-crop',view.ref); setBox('opt-crop',view.opt);
  el('ref-crop').setAttribute('aria-label',`${view.label} of source reference ${current.name}`);
  el('opt-crop').setAttribute('aria-label',`${view.label} of selected derivative ${current.name}`);
  const val=Number(zoom.value);el('zoom-value').value=`${val.toFixed(val%1===0?1:2)}×`;
  panX.disabled=panY.disabled=val===1;
  panX.setAttribute('aria-valuetext',`${panX.value}% from left`);panY.setAttribute('aria-valuetext',`${panY.value}% from top`);
  zoom.setAttribute('aria-valuetext',`${zoom.value} times enlargement`);
  [...el('views').querySelectorAll('button')].forEach((b,i)=>b.setAttribute('aria-pressed',String(i===viewIndex)));
}
function reset() { zoom.value='1';panX.value=panY.value='50';renderInspection(); }
function selectView(i){viewIndex=i;reset();announce(`${current.name}, ${current.views[i].label}, zoom reset.`);}
function selectAsset(key) {
  if(!Object.hasOwn(assets,key)) return;
  current=assets[key];currentKey=key;viewIndex=0;
  document.querySelectorAll('[data-asset]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.asset===key)));
  el('asset-kind').textContent=current.kind;el('asset-title').textContent=current.name;el('asset-credit').textContent=`${current.credit} · Poly Haven · CC0 1.0`;
  el('triangles').textContent=current.triangles.map(formatInt).join(' → ');el('tri-note').textContent=`${((1-current.triangles[1]/current.triangles[0])*100).toFixed(1)}% fewer`;
  el('bytes').textContent=current.bytes.map(formatSize).join(' → ');el('byte-note').textContent=`${((1-current.bytes[1]/current.bytes[0])*100).toFixed(2)}% smaller`;
  el('silhouette').textContent=`${(100*current.iou).toFixed(2)}%`;el('scale').textContent=current.scale;
  el('ref-caption').textContent=current.ref;el('opt-caption').textContent=current.opt;el('observation').textContent=current.observation;el('limitation').textContent=current.limitation;
  const root=`../${current.dir}/`, image=root+'comparison.jpg';
  ['ref-img','opt-img'].forEach(id=>{el(id).setAttribute('href',image);el(id).setAttribute('width',current.image[0]);el(id).setAttribute('height',current.image[1]);});
  el('comparison').src=image;el('comparison').alt=current.alt;el('comparison').width=current.image[0];el('comparison').height=current.image[1];
  el('download').href=root+current.file;el('full').href=image;el('readme').href=root+'README.md';el('validation').href=root+'validation.json';el('pins').href=root+'source-pins.json';el('source').href=`https://polyhaven.com/a/${current.source}`;el('source').textContent=`Poly Haven · ${current.name}`;
  el('views').replaceChildren(...current.views.map((v,i)=>{const b=document.createElement('button');b.type='button';b.textContent=v.label;b.dataset.view=String(i);b.setAttribute('aria-pressed',String(i===0));return b;}));
  reset();announce(`${current.name} selected. ${formatInt(current.triangles[1])} triangles, native validation passed.`);
}
document.querySelectorAll('[data-asset]').forEach(b=>b.addEventListener('click',()=>selectAsset(b.dataset.asset)));
el('views').addEventListener('click',e=>{const b=e.target.closest('button[data-view]');if(b)selectView(Number(b.dataset.view));});
[zoom,panX,panY].forEach(input=>input.addEventListener('input',renderInspection));el('reset').addEventListener('click',()=>{reset();announce('Matched detail zoom and position reset.');});
// The HTML includes a meaningful default even without JS. Initialize matching metadata.
selectAsset(currentKey);
