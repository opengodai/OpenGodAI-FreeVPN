//! Pointer gestures preserve vertical scrolling and never delete without confirmation.
use leptos::prelude::*;
use wasm_bindgen::JsCast;

#[component]
pub(crate) fn Surface(#[prop(into)] action: ViewFn, children: Children) -> impl IntoView {
    let x = RwSignal::new(0_f64);
    let moving = RwSignal::new(false);
    let start = StoredValue::new((0_f64, 0_f64, 0_f64));
    let engaged = StoredValue::new(false);
    view! {
        <div class="swipe-surface" class:revealed=move || x.get() < -20.>
            <div class="swipe-action" style:visibility=move || if x.get() < -20. {"visible"} else {"hidden"}>
                {action.run()}
            </div>
            <div class="swipe-front" class:dragging=move || moving.get()
                style:transform=move || format!("translateX({}px)", x.get())
                on:pointerdown=move |e| { start.set_value((e.client_x() as f64,e.client_y() as f64,x.get_untracked()));engaged.set_value(false); }
                on:pointermove=move |e| {
                    if e.buttons()==0 {return;}
                    let (sx,sy,origin)=start.get_value();let dx=e.client_x() as f64-sx;let dy=e.client_y() as f64-sy;
                    if !engaged.get_value() && dx.abs()>10. && dx.abs()>dy.abs()*1.3 {
                        engaged.set_value(true);moving.set(true);
                        if let Some(element)=e.current_target().and_then(|t|t.dyn_into::<web_sys::Element>().ok()) {let _=element.set_pointer_capture(e.pointer_id());}
                    }
                    if engaged.get_value() {e.prevent_default();x.set((origin+dx).clamp(-88.,0.));}
                }
                on:pointerup=move |e| { if engaged.get_value(){e.prevent_default();x.set(if x.get_untracked() < -36. {-80.}else{0.});} moving.set(false); }
                on:pointercancel=move |_| {x.set(if x.get_untracked() < -36. {-80.}else{0.}); moving.set(false);}
                on:click=move |e| {if engaged.get_value(){e.prevent_default();e.stop_propagation();engaged.set_value(false);}}
                on:keydown=move |e| {if e.key()=="Escape" {x.set(0.);}}>
                {children()}
            </div>
        </div>
    }
}
