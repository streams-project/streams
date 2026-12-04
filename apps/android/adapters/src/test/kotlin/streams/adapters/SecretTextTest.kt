package streams.adapters

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SecretTextTest {
    @Test
    fun bytes_that_are_no_text_read_back_whole() {
        val bytes = byteArrayOf(0x0a, 0x02, 0x72, 0x74, 0xff.toByte(), 0x00)
        assertArrayEquals(bytes, SecretText.read(SecretText.write(bytes)))
    }

    @Test
    fun a_value_an_earlier_build_kept_as_text_reads_as_its_bytes() {
        val session = """{"refresh_token":"rt","user_id":"u1","email":"a@b.example"}"""
        assertArrayEquals(session.toByteArray(), SecretText.read(session))
        val key = "00112233445566778899aabbccddeeff"
        assertArrayEquals(key.toByteArray(), SecretText.read(key))
    }

    @Test
    fun what_is_written_carries_the_marker() {
        assertTrue(SecretText.write("{}".toByteArray()).startsWith(SecretText.MARK))
    }
}
