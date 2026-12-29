use crate::data::{LENGTH, SLOTS, WORDS};
use burn::{nn::{conv::{Conv1d, Conv1dConfig}, transformer::{TransformerEncoder, TransformerEncoderConfig, TransformerEncoderInput}, Dropout, DropoutConfig, Embedding, EmbeddingConfig, LayerNorm, LayerNormConfig, Linear, LinearConfig, PaddingConfig1d}, prelude::*, tensor::activation::{gelu, log_softmax, sigmoid, softmax, softplus, tanh}};
use serde::{Deserialize, Serialize};

const STEPS: usize = LENGTH / 4;
const MODES: usize = 4;
const FAR: f32 = -1e4;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)] pub enum Reader { Liquid, Transformer }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)] pub enum Goal { Direct, Energy }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)] pub struct Shape { pub reader: Reader, pub goal: Goal, pub width: usize }

#[derive(Module, Debug)]
pub struct Liquid { mix: Linear, near: Linear, far: Linear, speed: Linear, shift: Linear, #[module(skip)] width: usize }
impl Liquid {
    fn new(width: usize, device: &Device) -> Self {
        let l = |a: usize| LinearConfig::new(a, width).init(device);
        Liquid { mix: l(2 * width), near: l(width), far: l(width), speed: l(width), shift: l(width), width }
    }
    fn run(&self, x: &Tensor<3>, mask: &Tensor<3>, back: bool) -> Tensor<3> {
        let [batch, steps, _] = x.dims();
        let mut h = Tensor::<2>::zeros([batch, self.width], &x.device());
        let mut gap = Tensor::<2>::ones([batch, 1], &x.device());
        let mut out = Vec::with_capacity(steps);
        for k in 0..steps {
            let t = if back { steps - 1 - k } else { k };
            let here = x.clone().narrow(1, t, 1).squeeze_dim::<2>(1);
            let on = mask.clone().narrow(1, t, 1).squeeze_dim::<2>(1);
            let c = gelu(self.mix.forward(Tensor::cat(vec![here, h.clone()], 1)));
            let gate = sigmoid(self.speed.forward(c.clone()) * gap.clone() + self.shift.forward(c.clone()));
            let new = tanh(self.near.forward(c.clone())) * (gate.clone().neg() + 1.0) + tanh(self.far.forward(c)) * gate;
            h = new * on.clone() + h * (on.clone().neg() + 1.0);
            gap = (gap + 1.0) * (on.clone().neg() + 1.0) + on;
            out.push(h.clone());
        }
        if back { out.reverse() }
        Tensor::stack(out, 1)
    }
}

#[derive(Module, Debug)]
pub struct Ranker {
    word: Embedding, part: Embedding, place: Embedding, first: Conv1d, second: Conv1d, calm: LayerNorm, drop: Dropout,
    ahead: Option<Liquid>, behind: Option<Liquid>, join: Option<Linear>, mixer: Option<TransformerEncoder>,
    look: Linear, last: LayerNorm, direct: Option<Linear>, guess: Option<Linear>, tactic: Option<Embedding>,
    #[module(skip)] width: usize,
}
impl Shape {
    pub fn init(&self, device: &Device) -> Ranker {
        let w = self.width;
        let conv = || Conv1dConfig::new(w, w, 5).with_stride(2).with_padding(PaddingConfig1d::Explicit(2, 2)).init(device);
        let (liquid, direct) = (self.reader == Reader::Liquid, self.goal == Goal::Direct);
        Ranker {
            word: EmbeddingConfig::new(WORDS, w).init(device), part: EmbeddingConfig::new(4, w).init(device), place: EmbeddingConfig::new(STEPS, w).init(device),
            first: conv(), second: conv(), calm: LayerNormConfig::new(w).init(device), drop: DropoutConfig::new(0.2).init(),
            ahead: liquid.then(|| Liquid::new(w, device)), behind: liquid.then(|| Liquid::new(w, device)), join: liquid.then(|| LinearConfig::new(2 * w, w).init(device)),
            mixer: (!liquid).then(|| TransformerEncoderConfig::new(w, 2 * w, 4, 2).with_norm_first(true).init(device)),
            look: LinearConfig::new(w, 1).init(device), last: LayerNormConfig::new(w).init(device),
            direct: direct.then(|| LinearConfig::new(w, SLOTS).init(device)),
            guess: (!direct).then(|| LinearConfig::new(w, MODES * w).init(device)), tactic: (!direct).then(|| EmbeddingConfig::new(SLOTS, w).init(device)),
            width: w,
        }
    }
}
impl Ranker {
    fn read(&self, words: Tensor<2, Int>, parts: Tensor<2, Int>) -> Tensor<2> {
        let [batch, length] = words.dims();
        let on = words.clone().greater_elem(0).float().reshape([batch, STEPS, length / STEPS]).max_dim(2);
        let x = self.word.forward(words) + self.part.forward(parts);
        let x = gelu(self.first.forward(x.swap_dims(1, 2)));
        let x = self.drop.forward(self.calm.forward(gelu(self.second.forward(x)).swap_dims(1, 2)));
        let x = match (&self.ahead, &self.behind, &self.join, &self.mixer) {
            (Some(a), Some(b), Some(j), _) => x.clone() + j.forward(Tensor::cat(vec![a.run(&x, &on, false), b.run(&x, &on, true)], 2)),
            (_, _, _, Some(m)) => {
                let at = Tensor::<1, Int>::arange(0..STEPS as i64, &x.device()).unsqueeze::<2>().repeat_dim(0, batch);
                m.forward(TransformerEncoderInput::new(x + self.place.forward(at)).mask_pad(on.clone().squeeze_dim::<2>(2).equal_elem(0.0)))
            }
            _ => x,
        };
        let score = self.look.forward(x.clone()) + (on - 1.0) * -FAR;
        self.last.forward((softmax(score, 1) * x).sum_dim(1).squeeze_dim::<2>(1))
    }
    pub fn energy(&self, z: Tensor<2>) -> Option<Tensor<2>> {
        let (g, t) = (self.guess.as_ref()?, self.tactic.as_ref()?);
        let [batch, _] = z.dims();
        let guess = g.forward(z).reshape([batch, MODES, 1, self.width]);
        let all = Tensor::<1, Int>::arange(0..SLOTS as i64, &guess.device()).unsqueeze::<2>();
        let spot = t.forward(all).reshape([1, 1, SLOTS, self.width]);
        let far = (guess - spot).powi_scalar(2).sum_dim(3).squeeze_dim::<3>(3) / (self.width as f32).sqrt();
        Some(far.min_dim(1).squeeze_dim::<2>(1))
    }
    pub fn forward(&self, words: Tensor<2, Int>, parts: Tensor<2, Int>) -> Tensor<2> {
        let z = self.read(words, parts);
        match &self.direct { Some(d) => d.forward(z), None => self.energy(z).unwrap().neg() }
    }
}
pub fn loss(goal: Goal, score: Tensor<2>, run: Tensor<2>, gain: Tensor<2>, want: Tensor<2>) -> Tensor<1> {
    let masked = score.clone() + (run.clone() - 1.0) * -FAR;
    let good = gain.clone().greater_elem(0.0).float();
    match goal {
        Goal::Direct => {
            let won = (softmax(masked, 1) * gain).sum_dim(1);
            let each = (score.clone().clamp_min(0.0) - score.clone() * good + (score.abs().neg().exp() + 1.0).log()) * run.clone();
            won.mean().neg() + 1.0 + each.sum() / run.sum()
        }
        Goal::Energy => {
            let near = (log_softmax(masked, 1) * want).sum_dim(1).mean().neg();
            let bad = run * (good.clone().neg() + 1.0);
            let [batch, slots] = score.dims();
            let above = score.clone().reshape([batch, slots, 1]);
            let below = score.clone().reshape([batch, 1, slots]);
            let pairs = good.clone().reshape([batch, slots, 1]) * bad.reshape([batch, 1, slots]);
            let apart = (softplus(below - above + 1.0, 1.0) * pairs.clone()).sum() / pairs.sum().clamp_min(1.0);
            let deep = (score.neg() * good.clone()).sum() / good.sum();
            near + apart * 0.5 + deep * 0.05
        }
    }
}
