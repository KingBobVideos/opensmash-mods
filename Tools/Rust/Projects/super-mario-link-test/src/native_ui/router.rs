//! EIA-owned nested sequence preserving stock ARC config/logging factories.
use std::{ffi::CStr,sync::LazyLock};
use super::game::{hybrid::{self,HybridScene},scene::{Scene,SceneChanger,SceneInitContext,FixedBaseString64,SceneParameter},scene_vtable::{SceneImpl,SceneVtable}};
static VTABLE:LazyLock<SceneVtable>=LazyLock::new(||hybrid::vtable(dtor,deleting_dtor,on_enter,on_exit,tick));
#[derive(Clone,Copy,PartialEq)]
enum State {Start,Categories,Eia,Arc,Logging,Leaving,Done}
#[repr(C)]
pub struct EiaConfigRouter {base:HybridScene,state:State,frames:u32,registered:bool}
unsafe impl SceneImpl for EiaConfigRouter {
    const NAME:&'static CStr=c"ArcadiaConfigScene";
    fn create()->Box<Self> {
        let mut scene=Box::new(Self{base:HybridScene::new(&VTABLE),state:State::Start,frames:0,registered:false});
        unsafe{scene.base.construct();}scene
    }
    fn initialize(&mut self,_:&SceneInitContext) {}
    fn update(&mut self,_:&mut SceneChanger) {}
    fn request_exit(&mut self) {}
    fn is_exit_finished(&mut self)->bool {true}
}
impl EiaConfigRouter {
    unsafe fn open(&mut self,name:&str,state:State) {
        let parameter=if state==State::Categories {Some(SceneParameter::code(if self.state==State::Eia {1}else{0}))} else {None};
        self.base.driver.push_front(&FixedBaseString64::new(name),parameter.as_ref());self.state=state;self.frames=0;
    }
    unsafe fn unregister(&mut self) {
        if self.registered {self.registered=false;self.base.driver.unregister_table(super::TABLES.get().unwrap().children);}
    }
}
unsafe extern "C" fn dtor(_:*mut Scene) {}
unsafe extern "C" fn deleting_dtor(ptr:*mut Scene) {
    if ptr.is_null(){return;}
    let mut scene=Box::from_raw(ptr.cast::<EiaConfigRouter>());
    scene.unregister();scene.base.destruct();
}
unsafe extern "C" fn on_enter(ptr:*mut Scene,_:*const SceneInitContext) {
    let Some(scene)=ptr.cast::<EiaConfigRouter>().as_mut()else{return;};
    let Some(tables)=super::TABLES.get()else{scene.state=State::Leaving;return;};
    scene.base.driver.register_table(tables.children);scene.registered=true;
}
unsafe extern "C" fn on_exit(ptr:*mut Scene) {
    if let Some(scene)=ptr.cast::<EiaConfigRouter>().as_mut(){scene.unregister();}
}
unsafe extern "C" fn tick(ptr:*mut Scene,changer:*mut SceneChanger) {
    let Some(scene)=ptr.cast::<EiaConfigRouter>().as_mut()else{return;};
    scene.frames=scene.frames.saturating_add(1);
    if scene.state==State::Start {scene.open("EiaCategoryScene",State::Categories);return;}
    if scene.state==State::Leaving {
        if let Some(outer)=changer.as_mut().and_then(|c|c.owner()) {
            scene.state=State::Done;outer.exit_active_scene(0);
        }
        return;
    }
    if scene.state==State::Done || scene.frames<=1 || !scene.base.driver.drained(){return;}
    let code=scene.base.driver.exit_code;
    match scene.state {
        State::Categories if code==1=>scene.open("EiaStockArcConfig",State::Arc),
        State::Categories if code==2=>scene.open("EiaSettingsScene",State::Eia),
        State::Categories=>scene.state=State::Leaving,
        State::Eia=>scene.open("EiaCategoryScene",State::Categories),
        State::Arc if code==1=>scene.open("EiaStockArcLogging",State::Logging),
        State::Arc=>scene.open("EiaCategoryScene",State::Categories),
        State::Logging=>scene.open("EiaStockArcConfig",State::Arc),
        _=>{},
    }
}
