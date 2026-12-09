//! One path model, native PDF paths, tiny-skia raster paint and safe SVG.
use crate::parser::{PathCommand,VectorSpec};
use crate::assets::{RasterAsset,ImageKind};
use krilla::{color::rgb,geom::PathBuilder as PdfPathBuilder,num::NormalizedF32,paint::{Fill,Stroke}};
use tiny_skia::{Paint,PathBuilder,Pixmap,Transform,FillRule};

pub(super) fn pdf(surface:&mut krilla::surface::Surface<'_>,spec:&VectorSpec,x:f32,y:f32,scale:f32)->Result<(),String>{
    use PathCommand::*;
    for p in &spec.paths {
        let mut b=PdfPathBuilder::new();
        let tx=|v:f32| x+v*scale; let ty=|v:f32| y+v*scale;
        for cmd in &p.commands {
            match *cmd {
                Move(a,b1)=>b.move_to(tx(a),ty(b1)),
                Line(a,b1)=>b.line_to(tx(a),ty(b1)),
                Quad(a,b1,c,d)=>b.quad_to(tx(a),ty(b1),tx(c),ty(d)),
                Cubic(a,b1,c,d,e,f)=>b.cubic_to(tx(a),ty(b1),tx(c),ty(d),tx(e),ty(f)),
                Close=>b.close(),
            }
        }
        let path=b.finish().ok_or("Invalid PDF vector path")?;
        let opacity=NormalizedF32::new(p.opacity).ok_or("Invalid vector opacity")?;
        surface.set_fill(p.fill.map(|c|Fill{paint:rgb::Color::new(c[0],c[1],c[2]).into(),opacity,rule:Default::default()}));
        surface.set_stroke(p.stroke.map(|c|Stroke{
            paint:rgb::Color::new(c[0],c[1],c[2]).into(),width:p.stroke_width*scale,opacity,
            line_cap:krilla::paint::LineCap::Round,line_join:krilla::paint::LineJoin::Round,..Stroke::default()
        }));
        surface.draw_path(&path);
        // Do not leak path stroke or alpha into subsequent text and marks.
        surface.set_stroke(None);
        surface.set_fill(None);
    }
    Ok(())
}

pub(super) fn raster(pixmap:&mut Pixmap,spec:&VectorSpec,x:f32,y:f32,scale:f32)->Result<(),String>{
    use PathCommand::*;
    let transform=Transform::from_row(scale,0.0,0.0,scale,x,y);
    for p in &spec.paths {
        let mut b=PathBuilder::new();
        for cmd in &p.commands {
            match *cmd {
                Move(a,b1)=>b.move_to(a,b1),Line(a,b1)=>b.line_to(a,b1),
                Quad(a,b1,c,d)=>b.quad_to(a,b1,c,d),
                Cubic(a,b1,c,d,e,f)=>b.cubic_to(a,b1,c,d,e,f),Close=>b.close(),
            }
        }
        let path=b.finish().ok_or("Invalid raster vector path")?;
        let mut paint=Paint::default(); paint.anti_alias=true;
        let a=(p.opacity*255.0).round() as u8;
        if let Some(c)=p.fill {
            paint.set_color_rgba8(c[0],c[1],c[2],a);
            pixmap.fill_path(&path,&paint,FillRule::Winding,transform,None);
        }
        if let Some(c)=p.stroke {
            paint.set_color_rgba8(c[0],c[1],c[2],a);
            let stroke=tiny_skia::Stroke{width:p.stroke_width,line_cap:tiny_skia::LineCap::Round,
                line_join:tiny_skia::LineJoin::Round,..Default::default()};
            pixmap.stroke_path(&path,&paint,&stroke,transform,None);
        }
    }
    Ok(())
}

pub(super) fn asset(spec:&VectorSpec)->Result<RasterAsset,String>{
    spec.validate()?;
    let scale=2.0;
    let width=(spec.width*scale).ceil() as u32;
    let height=(spec.height*scale).ceil() as u32;
    let mut pixmap=Pixmap::new(width,height).ok_or("Invalid vector fallback size")?;
    raster(&mut pixmap,spec,0.0,0.0,scale)?;
    let bytes=pixmap.encode_png().map_err(|e|e.to_string())?;
    Ok(RasterAsset{bytes:bytes.into(),kind:ImageKind::Png,width,height})
}

pub(super) fn svg(spec:&VectorSpec)->String {
    use std::fmt::Write;
    use PathCommand::*;
    let color=|c:Option<[u8;3]>|c.map(|c|format!("#{:02X}{:02X}{:02X}",c[0],c[1],c[2])).unwrap_or_else(||"none".into());
    let mut out=format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" width="{}pt" height="{}pt" style="max-width:100%;height:auto" role="img" aria-label="{}"><title>{}</title>"#,
        spec.width,spec.height,spec.width,spec.height,super::html::esc_xml(&spec.alt),super::html::esc_xml(&spec.alt));
    for p in &spec.paths {
        let mut d=String::new();
        for cmd in &p.commands {
            match *cmd {
                Move(a,b)=>write!(d,"M{a} {b} "),
                Line(a,b)=>write!(d,"L{a} {b} "),
                Quad(a,b,c,e)=>write!(d,"Q{a} {b} {c} {e} "),
                Cubic(a,b,c,e,f,g)=>write!(d,"C{a} {b} {c} {e} {f} {g} "),
                Close=>write!(d,"Z "),
            }.unwrap();
        }
        write!(out,r#"<path d="{d}" fill="{}" stroke="{}" stroke-width="{}" fill-opacity="{}" stroke-opacity="{}" stroke-linecap="round" stroke-linejoin="round"/>"#,
            color(p.fill),color(p.stroke),p.stroke_width,p.opacity,p.opacity).unwrap();
    }
    out.push_str("</svg>");
    out
}
