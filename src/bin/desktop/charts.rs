//! Plotters bitmap rendering and egui texture presentation.
use eframe::egui;
use finance_tracker::{Summary, money};
use plotters::prelude::*;

const WIDTH: u32 = 330;
const HEIGHT: u32 = 222;
const INK: RGBColor = RGBColor(202, 218, 226);
const BACKGROUND: RGBColor = RGBColor(23, 32, 40);
const PALETTE: [RGBColor; 8] = [
    RGBColor(77, 201, 176),
    RGBColor(109, 164, 245),
    RGBColor(247, 186, 98),
    RGBColor(230, 128, 149),
    RGBColor(171, 144, 237),
    RGBColor(157, 204, 107),
    RGBColor(105, 195, 227),
    RGBColor(224, 158, 110),
];

pub(super) struct Charts {
    summary: Summary,
    pie: Result<Option<egui::TextureHandle>, String>,
    line: Result<egui::TextureHandle, String>,
}

impl Charts {
    pub(super) fn new(context: &egui::Context, summary: Summary) -> Self {
        let pie = (!summary.spending.is_empty())
            .then(|| {
                render(context, "spending", |root| {
                    let values: Vec<_> = summary.spending.values().map(|&n| n as f64).collect();
                    let colors: Vec<_> = (0..values.len())
                        .map(|n| PALETTE[n % PALETTE.len()])
                        .collect();
                    let labels = vec![""; values.len()];
                    root.draw(&Pie::new(&(165, 111), &91.0, &values, &colors, &labels))?;
                    Ok(())
                })
            })
            .transpose();
        let line = render(context, "cash-flow", |root| {
            let points: Vec<_> = summary
                .daily_net
                .iter()
                .enumerate()
                .map(|(i, &v)| ((i + 1) as f64, v as f64 / 100.0))
                .collect();
            let low = points.iter().map(|p| p.1).fold(0.0, f64::min);
            let high = points.iter().map(|p| p.1).fold(0.0, f64::max);
            let padding = ((high - low) * 0.1).max(0.01);
            let last = points.len() as f64;
            let mut chart = ChartBuilder::on(root)
                .margin(12)
                .x_label_area_size(34)
                .y_label_area_size(75)
                .build_cartesian_2d(1.0..last, (low - padding)..(high + padding))?;
            chart
                .configure_mesh()
                .x_labels(6)
                .y_labels(5)
                .x_desc("Day of month")
                .y_desc("Net ($)")
                .axis_style(INK)
                .label_style(("sans-serif", 11).into_font().color(&INK))
                .axis_desc_style(("sans-serif", 12).into_font().color(&INK))
                .light_line_style(RGBColor(41, 53, 63))
                .x_label_formatter(&|x| format!("{x:.0}"))
                .y_label_formatter(&|y| {
                    if high.abs().max(low.abs()) >= 100_000.0 {
                        format!("{y:.0e}")
                    } else {
                        format!("{y:.2}")
                    }
                })
                .draw()?;
            chart.draw_series(LineSeries::new(
                [(1.0, 0.0), (last, 0.0)],
                RGBColor(94, 112, 123),
            ))?;
            chart.draw_series(LineSeries::new(
                points.iter().copied(),
                PALETTE[0].stroke_width(2),
            ))?;
            chart.draw_series(
                points
                    .into_iter()
                    .map(|p| Circle::new(p, 2, PALETTE[0].filled())),
            )?;
            Ok(())
        });
        Self { summary, pie, line }
    }

    pub(super) fn show(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (name, amount) in [
                ("Income", self.summary.income),
                ("Expenses", self.summary.expenses),
                ("Net cash flow", self.summary.income - self.summary.expenses),
            ] {
                ui.group(|ui| {
                    ui.label(name);
                    ui.strong(money(amount));
                });
            }
        });
        ui.horizontal_top(|ui| {
            ui.group(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(WIDTH as f32);
                    ui.strong("Monthly spending by category");
                    match &self.pie {
                        Ok(Some(texture)) => {
                            ui.image(texture);
                            egui::ScrollArea::vertical()
                                .id_salt("spending_categories")
                                .max_height(82.0)
                                .show(ui, |ui| {
                                    for (i, (name, &value)) in
                                        self.summary.spending.iter().enumerate()
                                    {
                                        let RGBColor(r, g, b) = PALETTE[i % PALETTE.len()];
                                        ui.horizontal(|ui| {
                                            let (swatch, _) = ui.allocate_exact_size(
                                                egui::vec2(9.0, 9.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().circle_filled(
                                                swatch.center(),
                                                4.0,
                                                egui::Color32::from_rgb(r, g, b),
                                            );
                                            ui.label(format!(
                                                "{name} · {} ({:.1}%)",
                                                money(value),
                                                100.0 * value as f64 / self.summary.expenses as f64
                                            ));
                                        });
                                    }
                                });
                        }
                        Ok(None) => {
                            ui.label("No expenses for this month.");
                        }
                        Err(message) => {
                            ui.label(message);
                        }
                    }
                })
            });
            ui.group(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(WIDTH as f32);
                    ui.strong("Daily net cash flow");
                    match &self.line {
                        Ok(texture) => {
                            ui.image(texture);
                        }
                        Err(message) => {
                            ui.label(message);
                        }
                    }
                })
            });
        });
    }
}

type Bitmap<'a> = DrawingArea<BitMapBackend<'a>, plotters::coord::Shift>;

fn render(
    context: &egui::Context,
    label: &str,
    draw: impl FnOnce(&Bitmap<'_>) -> Result<(), Box<dyn std::error::Error>>,
) -> Result<egui::TextureHandle, String> {
    let mut pixels = vec![0; (WIDTH * HEIGHT * 3) as usize];
    {
        let root = BitMapBackend::with_buffer(&mut pixels, (WIDTH, HEIGHT)).into_drawing_area();
        root.fill(&BACKGROUND)
            .map_err(|e| format!("Chart background: {e}"))?;
        draw(&root).map_err(|e| format!("Could not render chart: {e}"))?;
        root.present().map_err(|e| format!("Chart output: {e}"))?;
    }
    let image = egui::ColorImage::from_rgb([WIDTH as usize, HEIGHT as usize], &pixels);
    Ok(context.load_texture(label, image, egui::TextureOptions::LINEAR))
}
