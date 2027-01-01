//! Startup UI protocol, separate from simulation and render ownership.
//! Only a real successful frame may dismiss the cinematic overlay.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(i32)]
pub(crate) enum Stage{World=1,Renderer=2,Fallback=3,FirstFrame=4,Ready=5}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Frame{Presented,Deferred,Failed}
#[derive(Default)]
pub(crate) struct Startup{stage:Option<Stage>}
impl Startup{
    pub(crate) fn ready(&self)->bool{self.stage==Some(Stage::Ready)}
    pub(crate) fn stage(&mut self,next:Stage)->Option<Stage>{
        if self.ready()||self.stage==Some(next)||next==Stage::Ready{return None;}
        self.stage=Some(next);Some(next)
    }
    pub(crate) fn frame(&mut self,frame:Frame)->Option<Stage>{
        if self.ready()||frame!=Frame::Presented{return None;}
        self.stage=Some(Stage::Ready);Some(Stage::Ready)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn only_real_present_completes_startup(){
        let mut a=Startup::default();
        assert_eq!(a.stage(Stage::World),Some(Stage::World));
        assert_eq!(a.stage(Stage::Renderer),Some(Stage::Renderer));
        assert_eq!(a.stage(Stage::FirstFrame),Some(Stage::FirstFrame));
        assert_eq!(a.stage(Stage::Ready),None);
        for _ in 0..20{assert_eq!(a.frame(Frame::Deferred),None);}
        assert!(!a.ready());
        assert_eq!(a.frame(Frame::Presented),Some(Stage::Ready));
        assert!(a.ready());
        assert_eq!(a.stage(Stage::Renderer),None);
        assert_eq!(a.frame(Frame::Presented),None);
    }
    #[test]fn failed_vulkan_waits_for_gles_success(){
        let mut a=Startup::default();a.stage(Stage::World);a.stage(Stage::Renderer);a.stage(Stage::FirstFrame);
        assert_eq!(a.frame(Frame::Failed),None);
        assert_eq!(a.stage(Stage::Fallback),Some(Stage::Fallback));
        assert_eq!(a.stage(Stage::Fallback),None);
        a.stage(Stage::FirstFrame);assert_eq!(a.frame(Frame::Deferred),None);
        assert_eq!(a.frame(Frame::Presented),Some(Stage::Ready));
    }
}
