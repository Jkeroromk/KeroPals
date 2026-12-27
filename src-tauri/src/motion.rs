// Input coordinates are relative to the client. A window move must never
// interrupt an in-progress layout transition or trigger a fresh UIA lookup.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point(pub f64, pub f64);


#[derive(Default)]
pub struct Motion {
    pub current: Option<Point>,
    velocity: Point,
}
impl Default for Point {
    fn default() -> Self { Self(0.,0.) }
}
impl Motion {
    pub fn step(&mut self, goal: Point, elapsed: f64) -> Point {
        let mut pos=self.current.unwrap_or(goal);
        let dt=elapsed.clamp(0.,0.05);
        // Exact critically damped spring. Carry velocity through retargets.
        fn axis(x: f64, v:&mut f64, goal:f64, dt:f64)->f64 {
            let delta=x-goal;
            if delta.abs()<0.35 && v.abs()<9. { *v=0.;return goal }
            let rate=29.;
            let decay=(-rate*dt).exp();
            let k=(*v+rate*delta)*dt;
            *v=(*v-rate*k)*decay;
            goal+(delta+k)*decay
        }
        pos.0=axis(pos.0,&mut self.velocity.0,goal.0,dt);
        pos.1=axis(pos.1,&mut self.velocity.1,goal.1,dt);
        self.current=Some(pos);
        pos
    }
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test] fn move_window_does_not_change_anchor(){
    let mut m=Motion::default();
    for x in 0..120{
        let local=m.step(Point(480.,620.),0.016);
        assert_eq!(x+local.0 as i32,x+480);
    }
 }
 #[test] fn sidebar_and_multiline_retarget(){
    for fps in [30,60,120] {
        let mut m=Motion::default();let dt=1./fps as f64;
        let start=Point(780.,650.);let goal=Point(500.,560.);
        assert_eq!(m.step(start,dt),start);
        let mut last=start;
        for i in 0..fps {
            let p=m.step(goal,dt);
            if i==0 {assert!(p.0>goal.0 && p.1>goal.1)}
            assert!(p.0<=last.0 && p.1<=last.1 && p.0>=goal.0 && p.1>=goal.1);
            last=p;
        }
        assert_eq!(last,goal);
        let p=m.step(start,dt);
        assert!(p.0>goal.0 && p.0<start.0);
    }
 }
}

pub fn dock_x(left:i32,right:i32,size:i32,side:u8)->i32{
    let inset=((right-left-size)/2).clamp(0,24);
    match side {0=>left+inset,1=>(left+right-size)/2,_=>right-size-inset}
}
#[test]
fn docking(){
    assert_eq!(dock_x(10,810,120,0),34);
    assert_eq!(dock_x(10,810,120,1),350);
    assert_eq!(dock_x(10,810,120,2),666);
}


pub type Anchor = (i32, i32, i32);

// A composition update can briefly return the editor instead of its frame.
// Hold the last good position until a real layout change survives a second read.
#[derive(Default)]
pub struct AnchorFilter {
    pub current: Option<Anchor>,
    candidate: Option<Anchor>,
}
impl AnchorFilter {
    pub fn pending(&self) -> bool {self.candidate.is_some()}
    pub fn reset(&mut self, cached: Option<Anchor>) {
        self.current = cached;
        self.candidate = None;
    }
    pub fn interrupt(&mut self) {
        self.candidate = None;
    }
    pub fn observe(&mut self, next: Anchor) -> Anchor {
        let near = |p: Anchor| p.0.abs_diff(next.0) <= 2 &&
            p.1.abs_diff(next.1) <= 2 && p.2.abs_diff(next.2) <= 2;
        if let Some(old) = self.current {
            if near(old) {
                self.candidate = None;
                return old;
            }
            if !self.candidate.is_some_and(near) {
                self.candidate = Some(next);
                return old;
            }
        }
        self.reset(Some(next));
        next
    }
}

pub fn dock_goal((left,right,top): Anchor, size:i32, side:u8, offset:[i32;2], dpi:u32) -> Point {
    let scale = if dpi == 0 { 1.0 } else { dpi as f64 / 96.0 };
    let dx = offset[0].clamp(-160,160) as f64 * scale;
    let dy = offset[1].clamp(-96,96) as f64 * scale;
    Point(dock_x(left,right,size,side) as f64 + dx, (top-size*80/100) as f64 + dy)
}

// The Persistent chip and the editor are siblings. The chip is centered in
// an otherwise empty row and its text changes width as the timer ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Badge {
    pub left:i32, pub right:i32, pub top:i32, pub bottom:i32,
}

pub fn avoid_badge(goal:Point, (left,right,_):Anchor, size:i32, badge:Option<Badge>, dpi:u32)->Point {
    let Some(chip)=badge else{return goal};
    let scale=if dpi==0 {1.0} else {dpi as f64/96.0};
    let margin=(18.0*scale).ceil() as i32;
    // Reserve room for the capsule padding and changing seconds. Pin the
    // center to the row when it differs only by rounding, to avoid a 1px bob.
    let mid=(left+right)/2;
    let mut center=(chip.left+chip.right)/2;
    if center.abs_diff(mid)<=3 {center=mid}
    let radius=((chip.right-chip.left+1)/2).max((76.0*scale).round() as i32)+margin;
    let before=center-radius-size;
    let after=center+radius;
    let x=goal.0.round() as i32;
    let y=goal.1.round() as i32;
    if x<=before || x>=after || y>chip.bottom+margin || y+size<chip.top-margin {return goal}
    // Prefer the nearer open slot, right on ties. Don't modify DOCK or the
    // saved calibration. Very narrow editors only have room above the chip.
    let fits_left=before>=left;
    let fits_right=after+size<=right;
    if fits_right && (!fits_left || after-x<=x-before+2) {
        Point(after as f64,goal.1)
    }else if fits_left {
        Point(before as f64,goal.1)
    }else {
        Point(goal.0,(chip.top-margin-size) as f64)
    }
}

#[test]
fn persistent_timer_is_never_a_landing_pad(){
    let anchor=(650,1571,878);
    let badge=Badge{left:1030,right:1191,top:834,bottom:859};
    let center=dock_goal(anchor,123,1,[0,0],120);
    assert_eq!(center,Point(1049.,780.));
    let next=avoid_badge(center,anchor,123,Some(badge),120);
    assert!(next.0>1209. && next.0+123.<=1571.);
    assert_eq!(next.1,780.);
    assert_eq!(avoid_badge(center,anchor,123,Some(Badge{left:1027,right:1195,..badge}),120),next);
    assert_eq!(avoid_badge(center,anchor,123,None,120),center);
    for side in [0,2] {
        let goal=dock_goal(anchor,123,side,[0,0],120);
        assert_eq!(avoid_badge(goal,anchor,123,Some(badge),120),goal);
    }
    let narrow=(945,1275,878);
    let over=avoid_badge(dock_goal(narrow,210,1,[0,0],120),narrow,210,Some(badge),120);
    assert!(over.1+210. < badge.top as f64);
}

#[test]
fn stable_while_composing_then_follow_a_new_line() {
    let mut filter = AnchorFilter::default();
    let start = (30,830,670);
    assert_eq!(filter.observe(start),start);
    for _ in 0..30 {
        assert_eq!(filter.observe((30,830,656)),start);
        assert_eq!(filter.observe((31,829,671)),start);
    }
    assert_eq!(filter.observe((30,830,640)),start);
    filter.interrupt();
    assert_eq!(filter.observe((30,830,640)),start);
    assert_eq!(filter.observe((30,830,641)),(30,830,641));
    filter.reset(None);
    assert_eq!(filter.observe((40,600,500)),(40,600,500));
}

#[test]
fn offsets_are_relative_to_the_dock_in_logical_pixels() {
    let anchor = (10,810,600);
    assert_eq!(dock_goal(anchor,120,1,[0,0],0),Point(350.,504.));
    assert_eq!(dock_goal(anchor,120,2,[12,-8],96),Point(678.,496.));
    assert_eq!(dock_goal(anchor,120,0,[-8,4],120),Point(24.,509.));
    assert_eq!(dock_goal(anchor,120,1,[12,-8],144),Point(368.,492.));
    assert_eq!(dock_goal(anchor,120,1,[999,-999],192),Point(670.,312.));
}

// A preview is temporary. Never write its target into foreground history.
pub fn target(available:u8, selected:Option<usize>, preview:Option<usize>) -> Option<usize> {
    let present = |&i:&usize| i < 2 && available & (1u8 << i) != 0;
    preview.filter(present).or_else(|| selected.filter(present))
        .or_else(|| (0..2).find(present))
}

#[test]
fn preview_never_displaces_the_last_active_client() {
    assert_eq!(target(3,Some(1),Some(0)),Some(0));
    assert_eq!(target(3,Some(1),None),Some(1));
    assert_eq!(target(2,Some(0),Some(0)),Some(1));
    assert_eq!(target(1,None,None),Some(0));
    assert_eq!(target(0,Some(0),Some(1)),None);
}

// Only an existing chat host can lend focus to a transient IME surface.
// A real app switch must demote both overlays on the very next tick.
pub fn keep_input_owner(chat:bool, ime:bool, null:bool, gap_ms:u128)->bool {
    chat && (ime || (null && gap_ms < 150))
}

#[test]
fn chinese_candidates_do_not_cycle_the_foreground_band() {
    for _ in 0..100 {
        assert!(keep_input_owner(true,true,false,500));
        assert!(keep_input_owner(true,false,true,12));
    }
    assert!(!keep_input_owner(true,false,false,1));
    assert!(!keep_input_owner(true,false,true,150));
    assert!(!keep_input_owner(false,true,false,12));
}
