package streams.ports

import contract.v1.CalendarDay
import contract.v1.Features
import contract.v1.Hello
import contract.v1.ScreenName
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * How `features.accounts_required` in the server's hello becomes `Seen.accountsRequired`, which is
 * what both doors read to decide whether a visitor is shown a way to Home.
 *
 * The hello is the protobuf message the host reads off the wire (decision 82). An absent field is
 * `hasAccountsRequired() == false`, which is exactly the case a missed check would read as false.
 */
class AccountsRequiredTest {
    /** The server's hello with `accounts_required` set to [flag], or left out of it when [flag] is null. */
    private fun hello(flag: Boolean?): Hello {
        val features = Features.newBuilder().apply { if (flag != null) setAccountsRequired(flag) }
        return Hello.newBuilder().setFeatures(features).build()
    }

    @Test
    fun `a hello that says accounts are required leaves them required`() {
        assertEquals(true, accountsRequiredAfter(hello(true), before = true))
        assertEquals(true, accountsRequiredAfter(hello(true), before = false))
    }

    @Test
    fun `a hello that says accounts are off lets a visitor in`() {
        assertEquals(false, accountsRequiredAfter(hello(false), before = true))
    }

    /** The contract: with no answer from the server, accounts are required. */
    @Test
    fun `a hello that does not say makes accounts required, whatever was known before`() {
        assertEquals(true, accountsRequiredAfter(hello(null), before = true))
        assertEquals(true, accountsRequiredAfter(hello(null), before = false), "an earlier hello's visitor access is not kept")
    }

    @Test
    fun `a view with no hello keeps what was known`() {
        assertEquals(true, accountsRequiredAfter(null, before = true))
        assertEquals(false, accountsRequiredAfter(null, before = false))
    }

    /** Before any hello a screen is drawn from `Seen()`, and the secure default is the one it gets. */
    @Test
    fun `a viewer who has heard nothing is shown the sign in door`() {
        assertEquals(true, Seen().accountsRequired)
    }

    @Test
    fun `a title key reads from its text and writes back to it`() {
        assertEquals("movie:550", titleKey("movie:550")?.text)
        assertEquals("tv:1399", titleKey("tv:1399")?.text)
        assertEquals(null, titleKey("550"))
        assertEquals(null, titleKey("movie:0"))
        assertEquals(null, titleKey("book:1"))
    }

    @Test
    fun `generated values keep the display and routing vocabulary`() {
        assertEquals("my-list", ScreenName.SCREEN_NAME_MY_LIST.text)
        assertEquals("/browse/my-list", contract.Address.of(ScreenName.SCREEN_NAME_MY_LIST.text))
        assertEquals("2026-12-04", CalendarDay.newBuilder().setYmd(20261204).build().text)
    }
}
