//! A tiny optional DSL. All expressions still resolve to ordinary Rust
//! Element values. The parenthesized escape can embed application components.
#[macro_export]
macro_rules! row {
    ($($e:expr),* $(,)?)=>{$crate::row()$(.child($e))*}
}
#[macro_export]
macro_rules! col {
    ($($e:expr),* $(,)?)=>{$crate::column()$(.child($e))*}
}
#[macro_export]
macro_rules! stack {
    ($($e:expr),* $(,)?)=>{$crate::stack()$(.child($e))*}
}
#[macro_export]
macro_rules! ui {
    (@group Row)=>{$crate::row()};
    (@group Column)=>{$crate::column()};
    (@group Card)=>{$crate::card()};
    (@group Stack)=>{$crate::stack()};
    (@group Grid)=>{$crate::grid(1)};
    (@leaf Text($($args:tt)*))=>{$crate::text($($args)*)};
    (@leaf Image($($args:tt)*))=>{$crate::picture($($args)*)};
    (@leaf Space($($args:tt)*))=>{$crate::space($($args)*)};
    (@leaf Spacer($($args:tt)*))=>{$crate::spacer($($args)*)};
    (@leaf Canvas($($args:tt)*))=>{$crate::canvas($($args)*)};
    (@leaf Component($($args:tt)*))=>{$crate::component($($args)*)};
    (@leaf Field($($args:tt)*))=>{$crate::field($($args)*)};
    (@leaf Input($($args:tt)*))=>{$crate::input($($args)*)};
    (@leaf Button($($args:tt)*))=>{$crate::button($($args)*)};
    (@leaf Toggle($($args:tt)*))=>{$crate::toggle($($args)*)};
    (@leaf Slider($($args:tt)*))=>{$crate::slider($($args)*)};
    (@leaf Checkbox($($args:tt)*))=>{$crate::checkbox($($args)*)};
    (@leaf Progress($($args:tt)*))=>{$crate::progress($($args)*)};
    (@leaf $fn:ident($($args:tt)*))=>{$fn($($args)*)};
    (@kids $base:expr;) => {$base};
    (@kids $base:expr; , $($tail:tt)*)=>{$crate::ui!(@kids $base; $($tail)*)};
    (@kids $base:expr; ($child:expr) $($tail:tt)*)=>{
        $crate::ui!(@kids $base.child($child); $($tail)*)
    };
    (@kids $base:expr; $kind:ident($($args:tt)*) {$($kids:tt)*} $($tail:tt)*)=>{
        $crate::ui!(@kids $base.child($crate::ui!($kind($($args)*) {$($kids)*})); $($tail)*)
    };
    (@kids $base:expr; $kind:ident($($args:tt)*) $($tail:tt)*)=>{
        $crate::ui!(@leaf_mod $base; $crate::ui!(@leaf $kind($($args)*)); $($tail)*)
    };
    (@leaf_mod $base:expr; $child:expr; . $method:ident($($params:tt)*) $($tail:tt)*)=>{
        $crate::ui!(@leaf_mod $base; $child.$method($($params)*); $($tail)*)
    };
    (@leaf_mod $base:expr; $child:expr; $($tail:tt)*)=>{
        $crate::ui!(@kids $base.child($child); $($tail)*)
    };
    ($kind:ident($($name:ident : $value:expr),* $(,)?) {$($kids:tt)*})=>{
        $crate::ui!(@kids $crate::ui!(@group $kind)$(.$name($value))*; $($kids)*)
    };
}
