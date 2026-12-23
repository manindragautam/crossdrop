/*
 * Tiny pure-C QR Code generator (Byte mode, ECC Level L, Versions 1-4).
 * Encodes URLs up to 78 bytes with zero external dependencies.
 */
#ifndef CROSSDROP_QRCODE_H
#define CROSSDROP_QRCODE_H

#include <stdint.h>
#include <string.h>

typedef struct {
    int size;
    uint8_t modules[33 * 33]; /* max version 4 = 33x33 */
    uint8_t is_func[33 * 33];
} QRCode;

static inline int qr_get(const QRCode *q, int x, int y) {
    if (x < 0 || y < 0 || x >= q->size || y >= q->size) return 0;
    return q->modules[y * q->size + x];
}

static inline void qr_set_func(QRCode *q, int x, int y, int dark) {
    if (x < 0 || y < 0 || x >= q->size || y >= q->size) return;
    q->modules[y * q->size + x] = (uint8_t)(dark ? 1 : 0);
    q->is_func[y * q->size + x] = 1;
}

static inline uint8_t qr_gf_mul(uint8_t a, uint8_t b) {
    uint8_t r = 0;
    for (int i = 0; i < 8; i++) {
        if (b & 1) r ^= a;
        uint8_t hi = (uint8_t)(a & 0x80);
        a <<= 1;
        if (hi) a ^= 0x1D;
        b >>= 1;
    }
    return r;
}

static inline void qr_rs_encode(const uint8_t *data, int data_len, int ecc_len, uint8_t *ecc) {
    uint8_t gen[32];
    memset(gen, 0, sizeof(gen));
    gen[0] = 1;
    int deg = 0;
    uint8_t root = 1;
    for (int i = 0; i < ecc_len; i++) {
        for (int j = deg; j >= 0; j--) {
            gen[j + 1] ^= qr_gf_mul(gen[j], root);
        }
        deg++;
        root = qr_gf_mul(root, 2);
    }
    memset(ecc, 0, (size_t)ecc_len);
    for (int i = 0; i < data_len; i++) {
        uint8_t factor = (uint8_t)(data[i] ^ ecc[0]);
        memmove(ecc, ecc + 1, (size_t)(ecc_len - 1));
        ecc[ecc_len - 1] = 0;
        for (int j = 0; j < ecc_len; j++) {
            ecc[j] ^= qr_gf_mul(gen[j + 1], factor);
        }
    }
}

static inline void qr_draw_finder(QRCode *q, int cx, int cy) {
    for (int dy = -4; dy <= 4; dy++) {
        for (int dx = -4; dx <= 4; dx++) {
            int adx = dx < 0 ? -dx : dx;
            int ady = dy < 0 ? -dy : dy;
            int dist = adx > ady ? adx : ady;
            int dark = (dist != 2 && dist != 4);
            qr_set_func(q, cx + dx, cy + dy, dark);
        }
    }
}

static inline void qr_draw_align(QRCode *q, int cx, int cy) {
    for (int dy = -2; dy <= 2; dy++) {
        for (int dx = -2; dx <= 2; dx++) {
            int adx = dx < 0 ? -dx : dx;
            int ady = dy < 0 ? -dy : dy;
            int dist = adx > ady ? adx : ady;
            qr_set_func(q, cx + dx, cy + dy, dist != 1);
        }
    }
}

static inline void qr_draw_format(QRCode *q, int mask) {
    /* ECC Level L = 01 */
    int data = (1 << 3) | mask;
    int rem = data;
    for (int i = 0; i < 10; i++) rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    int bits = ((data << 10) | rem) ^ 0x5412;

    for (int i = 0; i <= 5; i++) qr_set_func(q, 8, i, (bits >> i) & 1);
    qr_set_func(q, 8, 7, (bits >> 6) & 1);
    qr_set_func(q, 8, 8, (bits >> 7) & 1);
    qr_set_func(q, 7, 8, (bits >> 8) & 1);
    for (int i = 9; i < 15; i++) qr_set_func(q, 14 - i, 8, (bits >> i) & 1);

    for (int i = 0; i < 8; i++) qr_set_func(q, q->size - 1 - i, 8, (bits >> i) & 1);
    for (int i = 8; i < 15; i++) qr_set_func(q, 8, q->size - 15 + i, (bits >> i) & 1);
    qr_set_func(q, 8, q->size - 8, 1);
}

static inline int qr_encode_text(QRCode *q, const char *text) {
    /* Version 1-4 ECC Level L specs: (size, data_cw, ecc_cw, align_pos) */
    static const int v_size[5]  = {0, 21, 25, 29, 33};
    static const int v_data[5]  = {0, 19, 34, 55, 80};
    static const int v_ecc[5]   = {0, 7,  10, 15, 20};
    static const int v_align[5] = {0, 0,  18, 22, 26};

    int len = (int)strlen(text);
    int ver = 0;
    for (int v = 1; v <= 4; v++) {
        if (len + 2 <= v_data[v]) { ver = v; break; }
    }
    if (ver == 0) return 0;

    memset(q, 0, sizeof(*q));
    q->size = v_size[ver];
    int data_cw = v_data[ver];
    int ecc_cw = v_ecc[ver];

    /* Build bit stream: mode 0100 (byte), 8-bit length, payload, terminator, pad bytes */
    uint8_t cw[100];
    memset(cw, 0, sizeof(cw));
    int bit_pos = 0;
    #define QR_PUT_BITS(val, nbits) do { \
        for (int _b = (nbits) - 1; _b >= 0; _b--) { \
            if (((val) >> _b) & 1) cw[bit_pos >> 3] |= (uint8_t)(0x80 >> (bit_pos & 7)); \
            bit_pos++; \
        } \
    } while (0)

    QR_PUT_BITS(0x4, 4);
    QR_PUT_BITS(len, 8);
    for (int i = 0; i < len; i++) QR_PUT_BITS((unsigned char)text[i], 8);
    int rem_bits = data_cw * 8 - bit_pos;
    QR_PUT_BITS(0, rem_bits < 4 ? rem_bits : 4);
    while (bit_pos & 7) bit_pos++;
    int byte_pos = bit_pos >> 3;
    uint8_t pad = 0xEC;
    while (byte_pos < data_cw) {
        cw[byte_pos++] = pad;
        pad = (pad == 0xEC) ? 0x11 : 0xEC;
    }
    #undef QR_PUT_BITS

    uint8_t ecc[24];
    qr_rs_encode(cw, data_cw, ecc_cw, ecc);
    for (int i = 0; i < ecc_cw; i++) cw[data_cw + i] = ecc[i];
    int total_bits = (data_cw + ecc_cw) * 8;

    /* Draw function patterns */
    qr_draw_finder(q, 3, 3);
    qr_draw_finder(q, q->size - 4, 3);
    qr_draw_finder(q, 3, q->size - 4);
    if (v_align[ver]) qr_draw_align(q, v_align[ver], v_align[ver]);
    for (int i = 0; i < q->size; i++) {
        if (!q->is_func[6 * q->size + i]) qr_set_func(q, i, 6, (i & 1) == 0);
        if (!q->is_func[i * q->size + 6]) qr_set_func(q, 6, i, (i & 1) == 0);
    }
    qr_draw_format(q, 0);

    /* Place data bits in zig-zag columns */
    int bi = 0;
    for (int right = q->size - 1; right >= 1; right -= 2) {
        if (right == 6) right = 5;
        for (int vert = 0; vert < q->size; vert++) {
            for (int j = 0; j < 2; j++) {
                int x = right - j;
                int upward = ((right + 1) & 2) == 0;
                int y = upward ? (q->size - 1 - vert) : vert;
                if (!q->is_func[y * q->size + x] && bi < total_bits) {
                    int dark = (cw[bi >> 3] >> (7 - (bi & 7))) & 1;
                    /* Mask 0: (x + y) % 2 == 0 */
                    if (((x + y) & 1) == 0) dark ^= 1;
                    q->modules[y * q->size + x] = (uint8_t)dark;
                    bi++;
                }
            }
        }
    }
    return 1;
}

#endif
