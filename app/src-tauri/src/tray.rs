use tauri::{AppHandle,Listener,Manager};
use tauri::menu::{Menu,MenuItem,CheckMenuItem,PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::image::Image;
use crate::{AppState,config::AppSettings};

pub fn setup_tray(app:&AppHandle,initial:&AppSettings)->tauri::Result<()> {
 let title=MenuItem::with_id(app,"title","今天笨了吗？",false,None::<&str>)?;
 let settings=MenuItem::with_id(app,"settings","打开设置",true,None::<&str>)?;
 let kiss=MenuItem::with_id(app,"kiss","亲亲一下",true,None::<&str>)?;
 let show=MenuItem::with_id(app,"show","显示 / 隐藏大笨狗",true,None::<&str>)?;
 let through=CheckMenuItem::with_id(app,"through","鼠标穿透",true,initial.click_through_locked,None::<&str>)?;
 let pause=CheckMenuItem::with_id(app,"pause","暂停键鼠监听",true,initial.listening_paused,None::<&str>)?;
 let reset=MenuItem::with_id(app,"reset","重置位置",true,None::<&str>)?;
 let quit=MenuItem::with_id(app,"quit","退出大笨狗",true,None::<&str>)?;
 let sep=PredefinedMenuItem::separator(app)?;
 let menu=Menu::with_items(app,&[&title,&settings,&kiss,&show,&through,&pause,&reset,&sep,&quit])?;
 let ct=through.clone();let pa=pause.clone();
 app.listen("kuro-settings",move|e|{if let Ok(s)=serde_json::from_str::<AppSettings>(e.payload()) {let _=ct.set_checked(s.click_through_locked);let _=pa.set_checked(s.listening_paused);}});
 TrayIconBuilder::with_id("bigdumbdog-tray").icon(Image::from_bytes(include_bytes!("../icons/tray-icon.png"))?)
  .tooltip("今天笨了吗？").menu(&menu).show_menu_on_left_click(true)
  .on_menu_event(|app,e|match e.id().as_ref(){
   "settings"=>{let a=app.clone();tauri::async_runtime::spawn(async move{let _=crate::open_context_menu(a).await;});},
   "kiss"=>crate::bigdumbdog_kiss(app.clone()),
   "show"=>crate::set_pet_visible(app,!crate::is_pet_visible(app)),
   "through"|"pause"=>{let mut s=app.state::<AppState>().settings.lock().unwrap().clone();
     if e.id().as_ref()=="through"{s.click_through_locked=!s.click_through_locked;}else{s.listening_paused=!s.listening_paused;}
     crate::update_settings(app.clone(),app.state::<AppState>(),s);},
   "reset"=>crate::reset_window_position(app),
   "quit"=>{app.exit(0);},
   _=>{}
  }).build(app)?;
 Ok(())
}
