// Short, non-musical keycap sounds. The two hands use slightly different
// resonances. Synthesize the small WAV buffers once and keep them alive for
// asynchronous PlaySoundW. No microphone, file access or system volume changes.
use std::sync::OnceLock;

#[link(name="winmm")]
extern "system" {
    fn PlaySoundW(sound:*const u16, module:isize, flags:u32)->i32;
}
const RATE:u32=24000;
const COUNT:u32=1440;

fn keycap(right:bool, gain:f32)->Vec<u8>{
    let bytes=COUNT*2;
    let mut wav=Vec::with_capacity((44+bytes) as usize);
    wav.extend(b"RIFF");
    wav.extend((36+bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes()); // PCM
    wav.extend(1u16.to_le_bytes()); // mono
    wav.extend(RATE.to_le_bytes());
    wav.extend((2*RATE).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    let mut seed:u32=if right {3621}else{5821};
    let mut prev=0.0;
    for i in 0..COUNT {
        let t=i as f32 / RATE as f32;
        seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise=seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let strike=(noise-prev)*0.26*(-530.0*t).exp();
        prev=noise;
        let phase=std::f32::consts::TAU*t*if right {1.04}else{0.97};
        let body=0.50*(344.0*phase).sin()*(-137.0*t).exp()
            +0.23*(878.0*phase).sin()*(-211.0*t).exp()
            +0.16*(2347.0*phase).sin()*(-375.0*t).exp();
        let rebound=if t>0.025 {noise*0.084*(-285.0*(t-0.025)).exp()}else{0.0};
        let edge=(t*3300.0).min(1.0)*((COUNT-1-i) as f32/64.0).min(1.0);
        let sample=((body+strike+rebound)*edge*gain*32767.0).round() as i16;
        wav.extend(sample.to_le_bytes());
    }
    wav
}

// A send can clear the editor and raise an edit event at the same time as
// the stop button appears. The reply signal takes precedence for sound.
pub fn audible(now:u32, edit:u32, generating:u32)->bool{
    edit!=0 && now.wrapping_sub(edit)<=950 &&
        (generating==0 || now.wrapping_sub(generating)>=1500)
}

#[test]
fn recent_edits_are_audible_only_outside_replies(){
    assert!(audible(2100,1900,0));
    assert!(audible(2100,1900,500));
    assert!(!audible(2100,1900,2000));
    assert!(!audible(2100,0,0));
    assert!(!audible(2100,1100,0));
    assert!(audible(35,u32::MAX-85,0));
}

pub fn play(right:bool,volume:u8){
    if !(1..=3).contains(&volume){return}
    static BANK:OnceLock<[[Vec<u8>;2];3]>=OnceLock::new();
    let bank=BANK.get_or_init(||[0.16,0.32,0.56].map(|v|[keycap(false,v),keycap(true,v)]));
    let sound=&bank[(volume-1) as usize][right as usize];
    const ASYNC_MEMORY_NODEFAULT_NOSTOP:u32=0x0001|0x0004|0x0002|0x0010;
    unsafe{PlaySoundW(sound.as_ptr().cast(),0,ASYNC_MEMORY_NODEFAULT_NOSTOP);}
}

#[test]
fn taps_are_bounded_silent_at_edges_and_distinct(){
    let left=keycap(false,0.56);
    assert_ne!(left,keycap(true,0.56));
    assert_eq!(&left[..4],b"RIFF");
    assert_eq!(left.len(),(44+COUNT*2) as usize);
    for side in [false,true] {
        let mut previous=0;
        for gain in [0.16,0.32,0.56] {
            let wav=keycap(side,gain);
            assert_eq!(&wav[44..46],&[0,0]);
            assert_eq!(&wav[wav.len()-2..],&[0,0]);
            let peak=wav[44..].chunks_exact(2)
                .map(|s|i16::from_le_bytes([s[0],s[1]]).unsigned_abs()).max().unwrap();
            assert!(peak>previous && peak<32000);
            previous=peak;
        }
    }
}
