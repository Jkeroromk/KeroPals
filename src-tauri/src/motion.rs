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
