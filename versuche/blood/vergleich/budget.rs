const WINDOW:u64=600_000;const LIMIT:u64=180_000;
#[derive(Default)]
struct History(std::collections::VecDeque<(u64, u64, u64)>);
impl History {
    fn push(&mut self, a: u64, b: u64) {
        while self
            .0
            .front()
            .is_some_and(|x| x.1 <= a.saturating_sub(WINDOW))
        {
            self.0.pop_front();
        }
        let before = self.0.back().map_or(0, |&(s, e, p)| p + (e - s));
        self.0.push_back((a, b, before));
    }
    fn used(&self, left: u64) -> u64 {
        let Some(&(s, e, p)) = self.0.back() else {
            return 0;
        };
        if e <= left {
            return 0;
        }
        let i = self.0.partition_point(|x| x.1 <= left);
        let (a, _, before) = self.0[i];
        p + (e - s) - before - left.saturating_sub(a)
    }
}

fn fits(h:&History,t:u64,d:u64)->bool{ let Some(end)=t.checked_add(d) else{return false}; if d==0||d>LIMIT{return false}
 h.0.back().is_none_or(|x|x.1<=t)&&h.used(end.saturating_sub(WINDOW))<=LIMIT-d }
fn rest(h:&History,t:u64,w:u64)->u64{ let w=w.min(LIMIT); if fits(h,t,w){return w} let(mut ja,mut nein)=(0,w+1); while nein-ja>1{let d=ja+(nein-ja)/2; if fits(h,t,d){ja=d}else{nein=d}} ja}
fn main(){ let a=std::time::Instant::now(); let mut h=History::default(); let(mut t,mut sum)=(0u64,0u64); let mut x=88172645463325252u64;
 for _ in 0..2_000_000{ x^=x<<13;x^=x>>7;x^=x<<17; t+=x%400; let d=rest(&h,t,1+x%300); if d>0{h.push(t,t+d);t+=d} sum+=d+rest(&h,t,180_000);} 
 println!("summe {sum}, {} ms",a.elapsed().as_millis()); }