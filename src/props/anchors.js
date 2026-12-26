// Anchor System. One record per character and per key pose (the 16 drawings of
// the exposure sheet). Coordinates are in the 320 px actor layer that the
// player stamps at (-4, -4 - 28 * keyboard). The player blends two records with
// the same a/b/p weights it uses for the drawings, so accessories travel with
// every synthesized in-between instead of snapping between key poses.
//
//   head  : x, y   centre of the hood at ear height
//           r      head roll in degrees (clockwise positive)
//           s      scale relative to Doudou's frontal head
//           top    crown height above the centre (hat seat)
//   eyes  : x, y, r, s   bridge of the nose, for eyewear
//   neck  : x, y, w      scarf / badge seat
//   occl  : polygons in layer space that are drawn IN FRONT of head
//           accessories for that pose (a raised paw during the wave).

const H=(x,y,r,s=1,top=100)=>({x,y,r,s,top});
const E=(x,y,r=0,s=1)=>({x,y,r,s});
const N=(x,y,w=150)=>({x,y,w});

// Doudou: measured from motion.webp alpha + hand-tuned against the face.
const doudou={
  head:[H(165,108,-4.4),H(163.5,108,-3.1),H(159,108,-1.3),H(157.2,107,-.9),
        H(157.9,110,.4),H(159.1,110,0),H(158.6,111,-1),H(159.4,116,-3.6,1,96),
        H(157.9,108,-1.5),H(158.4,108,-2),H(157.9,108,-1.3),H(158.8,108,-2),
        H(160,109,-1.6),H(160,109,-1.3),H(158.6,109,-2.4),H(158.4,109,-3.6)],
  eyes:[E(161,146,-4.4),E(160,146,-3.1),E(157.5,146,-1.3),E(157,146,-.9),
        E(157.5,148,.4),E(158.5,149,0),E(158.5,151,-1),E(159,157,-3.6),
        E(157.5,151,-1.5),E(158,151,-2),E(157.5,151,-1.3),E(158.5,151,-2),
        E(159,147,-1.6),E(159.5,146,-1.3),E(158.5,146,-2.4),E(158,146,-3.6)],
  neck:Array.from({length:16},(_,i)=>N(158,i===7?222:216)),
  occl:{
    13:[[236,206],[262,170],[300,176],[306,240],[262,256]],
    14:[[236,166],[256,132],[296,128],[312,190],[300,236],[256,232]],
    15:[[236,160],[256,124],[298,120],[314,186],[300,232],[256,226]]
  }
};

export const anchors={doudou};

// Until a character has authored anchors it borrows Doudou's, scaled to its
// own measured hood width. Authored tables replace this per character.
export const hoodScale={doudou:1,frog:.86,fox:.9,panda:1};

const lerp=(a,b,p)=>a+(b-a)*p;
function mix(A,B,p){
  const out={};
  for(const k in A)out[k]=typeof A[k]==='number'?lerp(A[k],B[k]??A[k],p):A[k];
  return out;
}

export function anchorAt(character,a,b,p){
  const table=anchors[character]||anchors.doudou;
  const scale=(anchors[character]?1:hoodScale[character]||1);
  const pick=k=>{
    const v=mix(table[k][a]??table[k][3],table[k][b]??table[k][3],p);
    if(scale!==1&&v.s)v.s*=scale;
    return v;
  };
  const occl=(p<.5?table.occl[a]:table.occl[b])||null;
  return {head:pick('head'),eyes:pick('eyes'),neck:pick('neck'),occl,pose:p<.5?a:b};
}
