package io.github.maya69.muxy

/**
 * Pure-Kotlin BLAKE3 hash implementation (standard 256-bit output, no native NDK needed).
 * Matches Rust `blake3::hash(bytes).to_hex()` byte-for-byte for cross-platform chunk verification.
 */
object MuxyBlake3 {
    private const val BLOCK_LEN = 64
    private const val CHUNK_LEN = 1024

    private const val CHUNK_START = 1
    private const val CHUNK_END = 2
    private const val PARENT = 4
    private const val ROOT = 8

    private val IV = intArrayOf(
        0x6A09E667.toInt(), 0xBB67AE85.toInt(), 0x3C6EF372.toInt(), 0xA54FF53A.toInt(),
        0x510E527F.toInt(), 0x9B05688C.toInt(), 0x1F83D9AB.toInt(), 0x5BE0CD19.toInt()
    )

    private val MSG_PERM = intArrayOf(
        2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8
    )

    private fun rotr(x: Int, n: Int): Int = (x ushr n) or (x shl (32 - n))

    private fun g(state: IntArray, a: Int, b: Int, c: Int, d: Int, mx: Int, my: Int) {
        state[a] = state[a] + state[b] + mx
        state[d] = rotr(state[d] xor state[a], 16)
        state[c] = state[c] + state[d]
        state[b] = rotr(state[b] xor state[c], 12)
        state[a] = state[a] + state[b] + my
        state[d] = rotr(state[d] xor state[a], 8)
        state[c] = state[c] + state[d]
        state[b] = rotr(state[b] xor state[c], 7)
    }

    private fun round(state: IntArray, m: IntArray) {
        g(state, 0, 4, 8, 12, m[0], m[1])
        g(state, 1, 5, 9, 13, m[2], m[3])
        g(state, 2, 6, 10, 14, m[4], m[5])
        g(state, 3, 7, 11, 15, m[6], m[7])
        g(state, 0, 5, 10, 15, m[8], m[9])
        g(state, 1, 6, 11, 12, m[10], m[11])
        g(state, 2, 7, 8, 13, m[12], m[13])
        g(state, 3, 4, 9, 14, m[14], m[15])
    }

    private fun permute(m: IntArray) {
        val copy = m.copyOf()
        for (i in 0 until 16) {
            m[i] = copy[MSG_PERM[i]]
        }
    }

    private fun compress(
        cv: IntArray,
        blockWords: IntArray,
        blockLen: Int,
        counter: Long,
        flags: Int
    ): IntArray {
        val state = IntArray(16)
        System.arraycopy(cv, 0, state, 0, 8)
        System.arraycopy(IV, 0, state, 8, 4)
        state[12] = counter.toInt()
        state[13] = (counter ushr 32).toInt()
        state[14] = blockLen
        state[15] = flags

        val m = blockWords.copyOf()
        round(state, m); permute(m)
        round(state, m); permute(m)
        round(state, m); permute(m)
        round(state, m); permute(m)
        round(state, m); permute(m)
        round(state, m); permute(m)
        round(state, m)

        for (i in 0 until 8) {
            state[i] = state[i] xor state[i + 8]
            state[i + 8] = state[i + 8] xor cv[i]
        }
        return state
    }

    private fun wordsFromLeBytes(bytes: ByteArray, offset: Int, len: Int): IntArray {
        val words = IntArray(16)
        var i = 0
        while (i < len) {
            val b = bytes[offset + i].toInt() and 0xFF
            words[i ushr 2] = words[i ushr 2] or (b shl ((i and 3) * 8))
            i++
        }
        return words
    }

    private class Output(
        val inputCv: IntArray,
        val blockWords: IntArray,
        val blockLen: Int,
        val counter: Long,
        val flags: Int
    ) {
        fun chainingValue(): IntArray =
            compress(inputCv, blockWords, blockLen, counter, flags).copyOf(8)

        fun rootBytes(): ByteArray {
            val out = compress(inputCv, blockWords, blockLen, counter, flags or ROOT)
            val bytes = ByteArray(32)
            for (i in 0 until 8) {
                val w = out[i]
                bytes[i * 4] = (w and 0xFF).toByte()
                bytes[i * 4 + 1] = ((w ushr 8) and 0xFF).toByte()
                bytes[i * 4 + 2] = ((w ushr 16) and 0xFF).toByte()
                bytes[i * 4 + 3] = ((w ushr 24) and 0xFF).toByte()
            }
            return bytes
        }
    }

    private fun parentOutput(leftCv: IntArray, rightCv: IntArray, key: IntArray): Output {
        val words = IntArray(16)
        System.arraycopy(leftCv, 0, words, 0, 8)
        System.arraycopy(rightCv, 0, words, 8, 8)
        return Output(key, words, BLOCK_LEN, 0L, PARENT)
    }

    private class ChunkState(val key: IntArray, val chunkCounter: Long) {
        var cv: IntArray = key.copyOf()
        val block = ByteArray(BLOCK_LEN)
        var blockLen = 0
        var blocksCompressed = 0

        fun len(): Int = BLOCK_LEN * blocksCompressed + blockLen

        private fun startFlag(): Int = if (blocksCompressed == 0) CHUNK_START else 0

        fun update(input: ByteArray, start: Int, count: Int) {
            var pos = start
            var rem = count
            while (rem > 0) {
                if (blockLen == BLOCK_LEN) {
                    val words = wordsFromLeBytes(block, 0, BLOCK_LEN)
                    cv = compress(cv, words, BLOCK_LEN, chunkCounter, startFlag()).copyOf(8)
                    blocksCompressed++
                    block.fill(0)
                    blockLen = 0
                }
                val take = minOf(BLOCK_LEN - blockLen, rem)
                System.arraycopy(input, pos, block, blockLen, take)
                blockLen += take
                pos += take
                rem -= take
            }
        }

        fun output(): Output = Output(
            inputCv = cv,
            blockWords = wordsFromLeBytes(block, 0, blockLen),
            blockLen = blockLen,
            counter = chunkCounter,
            flags = startFlag() or CHUNK_END
        )
    }

    fun hashHex(data: ByteArray, length: Int = data.size): String {
        val bytes = hash(data, length)
        val hex = CharArray(bytes.size * 2)
        val digits = "0123456789abcdef"
        for (i in bytes.indices) {
            val v = bytes[i].toInt() and 0xFF
            hex[i * 2] = digits[v ushr 4]
            hex[i * 2 + 1] = digits[v and 0x0F]
        }
        return String(hex)
    }

    fun hash(data: ByteArray, length: Int = data.size): ByteArray {
        var chunkState = ChunkState(IV, 0L)
        val cvStack = ArrayList<IntArray>()

        fun addChunkCv(newCv: IntArray, totalChunks: Long) {
            var cv = newCv
            var tc = totalChunks
            while ((tc and 1L) == 0L) {
                val left = cvStack.removeAt(cvStack.lastIndex)
                cv = parentOutput(left, cv, IV).chainingValue()
                tc = tc ushr 1
            }
            cvStack.add(cv)
        }

        var pos = 0
        while (pos < length) {
            if (chunkState.len() == CHUNK_LEN) {
                val chunkCv = chunkState.output().chainingValue()
                val totalChunks = chunkState.chunkCounter + 1L
                addChunkCv(chunkCv, totalChunks)
                chunkState = ChunkState(IV, totalChunks)
            }
            val take = minOf(CHUNK_LEN - chunkState.len(), length - pos)
            chunkState.update(data, pos, take)
            pos += take
        }

        var output = chunkState.output()
        var idx = cvStack.size
        while (idx > 0) {
            idx--
            output = parentOutput(cvStack[idx], output.chainingValue(), IV)
        }
        return output.rootBytes()
    }
}
