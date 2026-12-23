//! Pure-Rust QR Code generator (Byte mode, ECC Level L, Versions 1–6).
//! Encodes URLs up to 134 bytes with zero external dependencies.

pub const MAX_QR_SIZE: usize = 41; // Version 6 = 41x41

pub struct QrCode {
    pub size: usize,
    modules: [bool; MAX_QR_SIZE * MAX_QR_SIZE],
    is_func: [bool; MAX_QR_SIZE * MAX_QR_SIZE],
}

impl QrCode {
    pub fn get(&self, x: usize, y: usize) -> bool {
        if x >= self.size || y >= self.size {
            return false;
        }
        self.modules[y * self.size + x]
    }

    fn set_func(&mut self, x: isize, y: isize, dark: bool) {
        if x < 0 || y < 0 || x >= self.size as isize || y >= self.size as isize {
            return;
        }
        let idx = (y as usize) * self.size + (x as usize);
        self.modules[idx] = dark;
        self.is_func[idx] = true;
    }

    fn draw_finder(&mut self, cx: isize, cy: isize) {
        for dy in -4isize..=4 {
            for dx in -4isize..=4 {
                let dist = dx.abs().max(dy.abs());
                let dark = dist != 2 && dist != 4;
                self.set_func(cx + dx, cy + dy, dark);
            }
        }
    }

    fn draw_align(&mut self, cx: isize, cy: isize) {
        for dy in -2isize..=2 {
            for dx in -2isize..=2 {
                let dist = dx.abs().max(dy.abs());
                self.set_func(cx + dx, cy + dy, dist != 1);
            }
        }
    }

    fn draw_format(&mut self, mask: u32) {
        // ECC Level L = 01
        let data = (1u32 << 3) | mask;
        let mut rem = data;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        let bits = ((data << 10) | rem) ^ 0x5412;

        for i in 0..=5 {
            self.set_func(8, i as isize, ((bits >> i) & 1) != 0);
        }
        self.set_func(8, 7, ((bits >> 6) & 1) != 0);
        self.set_func(8, 8, ((bits >> 7) & 1) != 0);
        self.set_func(7, 8, ((bits >> 8) & 1) != 0);
        for i in 9..15 {
            self.set_func((14 - i) as isize, 8, ((bits >> i) & 1) != 0);
        }

        let s = self.size as isize;
        for i in 0..8 {
            self.set_func(s - 1 - i as isize, 8, ((bits >> i) & 1) != 0);
        }
        for i in 8..15 {
            self.set_func(8, s - 15 + i as isize, ((bits >> i) & 1) != 0);
        }
        self.set_func(8, s - 8, true);
    }

    pub fn encode(text: &str) -> Option<Self> {
        // Versions 1–6, ECC Level L (single RS block for v1–v5, 2 blocks for v6)
        struct Spec {
            size: usize,
            data_cw: usize,
            ecc_cw: usize,
            blocks: usize,
            align: isize,
        }
        const SPECS: [Spec; 6] = [
            Spec { size: 21, data_cw: 19,  ecc_cw: 7,  blocks: 1, align: 0  },
            Spec { size: 25, data_cw: 34,  ecc_cw: 10, blocks: 1, align: 18 },
            Spec { size: 29, data_cw: 55,  ecc_cw: 15, blocks: 1, align: 22 },
            Spec { size: 33, data_cw: 80,  ecc_cw: 20, blocks: 1, align: 26 },
            Spec { size: 37, data_cw: 108, ecc_cw: 26, blocks: 1, align: 30 },
            Spec { size: 41, data_cw: 136, ecc_cw: 18, blocks: 2, align: 34 },
        ];

        let bytes = text.as_bytes();
        let spec = SPECS.iter().find(|s| bytes.len() + 2 <= s.data_cw)?;

        let mut qr = Self {
            size: spec.size,
            modules: [false; MAX_QR_SIZE * MAX_QR_SIZE],
            is_func: [false; MAX_QR_SIZE * MAX_QR_SIZE],
        };

        // Bit stream: mode 0100 (byte), 8-bit length, payload, terminator, pad bytes
        let mut data = vec![0u8; spec.data_cw];
        let mut bit_pos = 0usize;
        fn put_bits(data: &mut [u8], bit_pos: &mut usize, val: u32, nbits: usize) {
            for b in (0..nbits).rev() {
                if ((val >> b) & 1) != 0 {
                    data[*bit_pos >> 3] |= 0x80 >> (*bit_pos & 7);
                }
                *bit_pos += 1;
            }
        }

        put_bits(&mut data, &mut bit_pos, 0x4, 4);
        put_bits(&mut data, &mut bit_pos, bytes.len() as u32, 8);
        for &byte in bytes {
            put_bits(&mut data, &mut bit_pos, byte as u32, 8);
        }
        let rem = (spec.data_cw * 8).saturating_sub(bit_pos);
        put_bits(&mut data, &mut bit_pos, 0, rem.min(4));
        while (bit_pos & 7) != 0 {
            bit_pos += 1;
        }
        let mut byte_pos = bit_pos >> 3;
        let mut pad = 0xECu8;
        while byte_pos < spec.data_cw {
            data[byte_pos] = pad;
            byte_pos += 1;
            pad = if pad == 0xEC { 0x11 } else { 0xEC };
        }

        // Reed-Solomon encoding + block interleaving
        let block_data_len = spec.data_cw / spec.blocks;
        let mut data_blocks = Vec::with_capacity(spec.blocks);
        let mut ecc_blocks = Vec::with_capacity(spec.blocks);
        for i in 0..spec.blocks {
            let chunk = &data[i * block_data_len..(i + 1) * block_data_len];
            data_blocks.push(chunk.to_vec());
            ecc_blocks.push(rs_encode(chunk, spec.ecc_cw));
        }

        let mut codewords = Vec::with_capacity(spec.data_cw + spec.ecc_cw * spec.blocks);
        for j in 0..block_data_len {
            for b in &data_blocks {
                codewords.push(b[j]);
            }
        }
        for j in 0..spec.ecc_cw {
            for e in &ecc_blocks {
                codewords.push(e[j]);
            }
        }
        let total_bits = codewords.len() * 8;

        // Function patterns
        let s = qr.size as isize;
        qr.draw_finder(3, 3);
        qr.draw_finder(s - 4, 3);
        qr.draw_finder(3, s - 4);
        if spec.align > 0 {
            qr.draw_align(spec.align, spec.align);
        }
        for i in 0..qr.size {
            if !qr.is_func[6 * qr.size + i] {
                qr.set_func(i as isize, 6, (i & 1) == 0);
            }
            if !qr.is_func[i * qr.size + 6] {
                qr.set_func(6, i as isize, (i & 1) == 0);
            }
        }
        qr.draw_format(0);

        // Zig-zag data placement with mask 0: (x + y) % 2 == 0
        let mut bi = 0usize;
        let mut right = s - 1;
        while right >= 1 {
            if right == 6 {
                right = 5;
            }
            for vert in 0..s {
                for j in 0..2 {
                    let x = (right - j) as usize;
                    let upward = ((right + 1) & 2) == 0;
                    let y = if upward { s - 1 - vert } else { vert } as usize;
                    let idx = y * qr.size + x;
                    if !qr.is_func[idx] && bi < total_bits {
                        let mut dark = ((codewords[bi >> 3] >> (7 - (bi & 7))) & 1) != 0;
                        if ((x + y) & 1) == 0 {
                            dark = !dark;
                        }
                        qr.modules[idx] = dark;
                        bi += 1;
                    }
                }
            }
            right -= 2;
        }

        Some(qr)
    }
}

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            r ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1D;
        }
        b >>= 1;
    }
    r
}

fn rs_encode(data: &[u8], ecc_len: usize) -> Vec<u8> {
    let mut gen = vec![0u8; ecc_len + 1];
    gen[0] = 1;
    let mut root = 1u8;
    for deg in 0..ecc_len {
        for j in (0..=deg).rev() {
            gen[j + 1] ^= gf_mul(gen[j], root);
        }
        root = gf_mul(root, 2);
    }

    let mut ecc = vec![0u8; ecc_len];
    for &byte in data {
        let factor = byte ^ ecc[0];
        ecc.copy_within(1.., 0);
        ecc[ecc_len - 1] = 0;
        for j in 0..ecc_len {
            ecc[j] ^= gf_mul(gen[j + 1], factor);
        }
    }
    ecc
}
