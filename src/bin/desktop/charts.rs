//! Plotters bitmap rendering and egui texture presentation.
use eframe::egui;
use finance_tracker::{Summary, money};
use plotters::prelude::*;

const PIE_SIZE: (u32, u32) = (640, 640);
const LINE_SIZE: (u32, u32) = (1200, 600);
const INK: RGBColor = RGBColor(42, 62, 85);
const BACKGROUND: RGBColor = RGBColor(255, 255, 255);
const PALETTE: [RGBColor; 8] = [
    RGBColor(40, 106, 181),
    RGBColor(30, 150, 135),
    RGBColor(217, 150, 50),
    RGBColor(230, 128, 149),
    RGBColor(171, 144, 237),
    RGBColor(157, 204, 107),
    RGBColor(105, 195, 227),
    RGBColor(224, 158, 110),
];

fn category_color(index: usize) -> RGBColor {
    if let Some(color) = PALETTE.get(index) {
        return *color;
    }
    let color = HSLColor((index as f64 * 0.618_034).fract(), 0.65, 0.42).to_rgba();
    RGBColor(color.0, color.1, color.2)
}

pub(super) struct Charts {
    summary: Summary,
    categories: Vec<(String, i128)>,
    pie: Result<Option<egui::TextureHandle>, String>,
    line: Result<egui::TextureHandle, String>,
}

impl Charts {
    pub(super) fn new(context: &egui::Context, mut summary: Summary) -> Self {
        let mut categories: Vec<_> = std::mem::take(&mut summary.spending).into_iter().collect();
        categories.sort_by_key(|(_, cents)| std::cmp::Reverse(*cents));
        let pie = (!categories.is_empty())
            .then(|| {
                render(context, "spending", PIE_SIZE, |root| {
                    let values: Vec<_> = categories.iter().map(|(_, n)| *n as f64).collect();
                    let colors: Vec<_> = (0..values.len()).map(category_color).collect();
                    let labels = vec![""; values.len()];
                    root.draw(&Pie::new(&(320, 320), &300.0, &values, &colors, &labels))?;
                    Ok(())
                })
            })
            .transpose();
        let line = render(context, "cash-flow", LINE_SIZE, |root| {
            let points: Vec<_> = summary
                .daily_net
                .iter()
                .enumerate()
                .map(|(i, &v)| ((i + 1) as f64, v as f64 / 100.0))
                .collect();
            let low = points.iter().map(|p| p.1).fold(0.0, f64::min);
            let high = points.iter().map(|p| p.1).fold(0.0, f64::max);
            if low == 0.0 && high == 0.0 {
                return Ok(());
            }
            let padding = ((high - low) * 0.1).max(0.05);
            let last = points.len() as f64;
            let mut chart = ChartBuilder::on(root)
                .margin(24)
                .x_label_area_size(80)
                .y_label_area_size(195)
                .build_cartesian_2d(1.0..last, (low - padding)..(high + padding))?;
            chart
                .configure_mesh()
                .x_labels(6)
                .y_labels(6)
                .max_light_lines(1)
                .x_desc("Day of month")
                .y_desc("Net ($)")
                .axis_style(INK)
                .label_style(("sans-serif", 40).into_font().color(&INK))
                .axis_desc_style(("sans-serif", 36).into_font().color(&INK))
                .light_line_style(RGBColor(225, 232, 240))
                .x_label_formatter(&|x| format!("{x:.0}"))
                .y_label_formatter(&|y| {
                    if high.abs().max(low.abs()) >= 100_000.0 {
                        format!("{:.0}k", y / 1000.0)
                    } else {
                        if high - low >= 10.0 {
                            format!("{y:.0}")
                        } else {
                            format!("{y:.2}")
                        }
                    }
                })
                .draw()?;
            chart.draw_series(LineSeries::new(
                [(1.0, 0.0), (last, 0.0)],
                RGBColor(94, 112, 123),
            ))?;
            chart.draw_series(LineSeries::new(
                points.iter().copied(),
                PALETTE[0].stroke_width(6),
            ))?;
            chart.draw_series(points.into_iter().map(|p| {
                Circle::new(
                    p,
                    6,
                    (if p.1 < 0.0 {
                        RGBColor(179, 71, 63)
                    } else if p.1 > 0.0 {
                        RGBColor(12, 121, 92)
                    } else {
                        PALETTE[0]
                    })
                    .filled(),
                )
            }))?;
            Ok(())
        });
        Self {
            summary,
            categories,
            pie,
            line,
        }
    }

    pub(super) fn show(&self, ui: &mut egui::Ui) {
        ui.columns(3, |columns| {
            for (column, (name, amount, color)) in columns.iter_mut().zip([
                (
                    "Income",
                    self.summary.income,
                    egui::Color32::from_rgb(14, 111, 84),
                ),
                (
                    "Expenses",
                    self.summary.expenses,
                    egui::Color32::from_rgb(159, 65, 52),
                ),
                (
                    "Net Cash Flow",
                    self.summary.income - self.summary.expenses,
                    if self.summary.expenses > self.summary.income {
                        egui::Color32::from_rgb(159, 65, 52)
                    } else {
                        super::BLUE
                    },
                ),
            ]) {
                egui::Frame::group(column.style())
                    .fill(egui::Color32::WHITE)
                    .inner_margin(10)
                    .show(column, |ui| {
                        ui.set_width((ui.available_width() - 2.0).max(60.0));
                        ui.label(name);
                        ui.label(
                            egui::RichText::new(money(amount))
                                .size(24.0)
                                .strong()
                                .color(color),
                        );
                    });
            }
        });
        ui.add_space(8.0);
        let wide = ui.available_width() >= 880.0;
        let width = if wide {
            (ui.available_width() - 50.0) / 2.0
        } else {
            ui.available_width() - 24.0
        };
        let layout = if wide {
            egui::Layout::left_to_right(egui::Align::Min)
        } else {
            egui::Layout::top_down(egui::Align::Min)
        };
        ui.with_layout(layout, |ui| {
            egui::Frame::group(ui.style())
                .fill(egui::Color32::WHITE)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        ui.strong("Monthly spending by category");
                        match &self.pie {
                            Ok(Some(texture)) => {
                                ui.horizontal_top(|ui| {
                                    let diameter = (width * 0.32).min(220.0);
                                    ui.add(
                                        egui::Image::new(texture)
                                            .fit_to_exact_size(egui::Vec2::splat(diameter)),
                                    );
                                    ui.vertical(|ui| {
                                        ui.set_width(width - diameter - 12.0);
                                        egui::Grid::new("category_legend")
                                            .min_col_width(0.0)
                                            .spacing([6.0, 6.0])
                                            .show(ui, |ui| {
                                                for (i, (name, value)) in
                                                    self.categories.iter().enumerate()
                                                {
                                                    let RGBColor(r, g, b) = category_color(i);
                                                    let (rect, _) = ui.allocate_exact_size(
                                                        egui::vec2(9.0, 12.0),
                                                        egui::Sense::hover(),
                                                    );
                                                    ui.painter().circle_filled(
                                                        rect.center(),
                                                        4.0,
                                                        egui::Color32::from_rgb(r, g, b),
                                                    );
                                                    ui.allocate_ui(
                                                        egui::vec2(
                                                            (width - diameter - 160.0)
                                                                .clamp(76.0, 160.0),
                                                            16.0,
                                                        ),
                                                        |ui| {
                                                            ui.add(egui::Label::new(name).wrap());
                                                        },
                                                    );
                                                    ui.monospace(money(*value));
                                                    ui.label(format!(
                                                        "{:.1}%",
                                                        100.0 * *value as f64
                                                            / self.summary.expenses as f64
                                                    ));
                                                    ui.end_row();
                                                }
                                            });
                                    });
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
            egui::Frame::group(ui.style())
                .fill(egui::Color32::WHITE)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        ui.strong("Daily net cash flow");
                        if self.summary.daily_net.iter().all(|v| *v == 0) {
                            ui.label("No net movement during this month.");
                            return;
                        }
                        match &self.line {
                            Ok(texture) => {
                                ui.add(
                                    egui::Image::new(texture)
                                        .fit_to_exact_size(egui::vec2(width, width * 0.5)),
                                );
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
    (width, height): (u32, u32),
    draw: impl FnOnce(&Bitmap<'_>) -> Result<(), Box<dyn std::error::Error>>,
) -> Result<egui::TextureHandle, String> {
    let mut pixels = vec![0; (width * height * 3) as usize];
    {
        let root = BitMapBackend::with_buffer(&mut pixels, (width, height)).into_drawing_area();
        root.fill(&BACKGROUND)
            .map_err(|e| format!("Chart background: {e}"))?;
        draw(&root).map_err(|e| format!("Could not render chart: {e}"))?;
        root.present().map_err(|e| format!("Chart output: {e}"))?;
    }
    let image = egui::ColorImage::from_rgb([width as usize, height as usize], &pixels);
    Ok(context.load_texture(label, image, egui::TextureOptions::LINEAR))
}
