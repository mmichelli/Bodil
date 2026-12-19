//! En rad med brikker eller knapper som brytes over flere linjer når det blir trangt,
//! hver så bred som den selv trenger. (libadwaita har en slik først fra 1.7, og Ubuntu
//! 24.04 har 1.5.)

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

mod imp {
    use super::*;
    use std::cell::Cell;

    #[derive(Default)]
    pub struct Flyt {
        pub mellomrom: Cell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Flyt {
        const NAME: &'static str = "EkornFlyt";
        type Type = super::Flyt;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Flyt {
        fn dispose(&self) {
            while let Some(barn) = self.obj().first_child() {
                barn.unparent();
            }
        }
    }

    impl Flyt {
        /// Størrelsen hvert barn selv trenger.
        fn barn(&self) -> Vec<(gtk::Widget, i32, i32)> {
            let mut ut = Vec::new();
            let mut neste = self.obj().first_child();
            while let Some(b) = neste {
                neste = b.next_sibling();
                if b.should_layout() {
                    let bredde = b.measure(gtk::Orientation::Horizontal, -1).1;
                    let hoyde = b.measure(gtk::Orientation::Vertical, -1).1;
                    ut.push((b, bredde, hoyde));
                }
            }
            ut
        }
    }

    impl WidgetImpl for Flyt {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, retning: gtk::Orientation, for_stoerrelse: i32) -> (i32, i32, i32, i32) {
            let barn: Vec<(i32, i32)> = self.barn().iter().map(|(_, b, h)| (*b, *h)).collect();
            let mellomrom = self.mellomrom.get();
            let alt: i32 = barn.iter().map(|(b, _)| *b).sum::<i32>() + mellomrom * (barn.len() as i32 - 1).max(0);
            if retning == gtk::Orientation::Horizontal {
                return (barn.iter().map(|(b, _)| *b).max().unwrap_or(0), alt, -1, -1);
            }
            let hoyde = super::plasser(&barn, if for_stoerrelse < 0 { alt } else { for_stoerrelse }, mellomrom).1;
            (hoyde, hoyde, -1, -1)
        }

        fn size_allocate(&self, bredde: i32, _hoyde: i32, _grunnlinje: i32) {
            let barn = self.barn();
            let maal: Vec<(i32, i32)> = barn.iter().map(|(_, b, h)| (*b, *h)).collect();
            let (plasser, _) = super::plasser(&maal, bredde, self.mellomrom.get());
            let høyre_mot_venstre = self.obj().direction() == gtk::TextDirection::Rtl;
            for ((b, w, h), (x, y)) in barn.iter().zip(plasser) {
                let w = (*w).min(bredde);
                let x = if høyre_mot_venstre { bredde - x - w } else { x };
                b.allocate(w, *h, -1, Some(gtk::gsk::Transform::new().translate(&gtk::graphene::Point::new(x as f32, y as f32))));
            }
        }
    }
}

glib::wrapper! {
    pub struct Flyt(ObjectSubclass<imp::Flyt>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Flyt {
    pub fn ny(klasse: &str, mellomrom: i32) -> Self {
        let flyt: Self = glib::Object::new();
        flyt.imp().mellomrom.set(mellomrom);
        flyt.add_css_class(klasse);
        flyt
    }

    pub fn legg(&self, barn: &impl IsA<gtk::Widget>) {
        barn.set_parent(self);
    }

    pub fn er_tom(&self) -> bool {
        self.first_child().is_none()
    }
}

/// Hvor hvert barn havner i en gitt bredde, og høyden det hele tar: fra venstre, og ned
/// på en ny linje når det neste ikke får plass.
fn plasser(barn: &[(i32, i32)], bredde: i32, mellomrom: i32) -> (Vec<(i32, i32)>, i32) {
    let (mut x, mut y, mut linjehoyde) = (0, 0, 0);
    let mut ut = Vec::with_capacity(barn.len());
    for (b, h) in barn {
        if x > 0 && x + b > bredde {
            x = 0;
            y += linjehoyde + mellomrom;
            linjehoyde = 0;
        }
        ut.push((x, y));
        x += b + mellomrom;
        linjehoyde = linjehoyde.max(*h);
    }
    (ut, y + linjehoyde)
}

#[cfg(test)]
mod tester {
    use super::plasser;

    #[test]
    fn det_som_ikke_faar_plass_gaar_ned_paa_neste_linje() {
        let barn = [(100, 30), (120, 30), (90, 40), (300, 30)];
        assert_eq!(plasser(&barn, 400, 8), (vec![(0, 0), (108, 0), (236, 0), (0, 48)], 78));
        assert_eq!(plasser(&barn, 230, 8), (vec![(0, 0), (108, 0), (0, 38), (0, 86)], 116));
        // Et barn som er bredere enn alt står alene på linja si.
        assert_eq!(plasser(&barn, 50, 8).0, vec![(0, 0), (0, 38), (0, 76), (0, 124)]);
        assert_eq!(plasser(&[], 400, 8), (vec![], 0));
    }
}
