package streams.ports

import contract.v1.AccountStep
import contract.v1.AccountStepState
import contract.v1.AccountStepView
import contract.v1.BrandValues
import contract.v1.CoreOut
import contract.v1.DeviceSignInView
import contract.v1.Features
import contract.v1.Hello
import contract.v1.Limits
import contract.v1.PlayView
import contract.v1.Profile
import contract.v1.ProfileList
import contract.v1.RouteTarget
import contract.v1.SessionView
import contract.v1.Target
import contract.v1.View
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** Each part of a view, absent and present. Absent must keep what was there: a default instance never wins. */
class MergeTest {
    private val route = RouteTarget.newBuilder().setTarget(Target.TARGET_HOME).build()
    private val profile = Profile.newBuilder().setId("p1").setName("Ada").build()
    private val before = Seen(
        route = route,
        device = DeviceSignInView.getDefaultInstance(),
        profiles = listOf(profile),
        play = PlayView.getDefaultInstance(),
        account = AccountStepView.newBuilder().setStep(AccountStep.ACCOUNT_STEP_SEND_CODE).setResendIn(30).build(),
        limits = Limits.newBuilder().setPasswordMin(8).build(),
        brand = "Before",
        accountsRequired = false,
        active = "p1",
    )

    @Test
    fun `a view that carries nothing changes nothing`() {
        assertEquals(before, before.after(View.getDefaultInstance()))
    }

    @Test
    fun `each part a view carries replaces the old one`() {
        val other = RouteTarget.newBuilder().setTarget(Target.TARGET_PROFILES).build()
        val two = Profile.newBuilder().setId("p2").setName("Bo").build()
        val hello = Hello.newBuilder()
            .setBrand(BrandValues.newBuilder().setName("After"))
            .setFeatures(Features.newBuilder().setAccountsRequired(true))
        val view = View.newBuilder()
            .setRoute(other)
            .setProfiles(ProfileList.newBuilder().addProfiles(two))
            .setHello(hello)
            .setSession(SessionView.newBuilder().setProfile("p2"))
            .build()
        val after = before.after(view)
        assertEquals(other, after.route)
        assertEquals(listOf(two), after.profiles)
        assertEquals("After", after.brand)
        assertEquals(true, after.accountsRequired)
        assertEquals("p2", after.active)
    }

    @Test
    fun `how far a sign in has got and what the server allows are kept until something newer comes`() {
        val sent = AccountStepView.newBuilder().setStep(AccountStep.ACCOUNT_STEP_SIGN_IN).setState(AccountStepState.ACCOUNT_STEP_STATE_SENDING).build()
        val moved = before.after(View.newBuilder().setAccount(sent).build())
        assertEquals(sent, moved.account)
        assertEquals(8, moved.limits.passwordMin)
        val limits = Limits.newBuilder().setPasswordMin(12).setCodeDigits(6).build()
        val after = moved.after(View.newBuilder().setHello(Hello.newBuilder().setLimits(limits)).build())
        assertEquals(limits, after.limits)
        assertEquals(sent, after.account)
        assertEquals(limits, after.after(View.newBuilder().setHello(Hello.getDefaultInstance()).build()).limits)
    }

    @Test
    fun `a session with no profile keeps the profile in use`() {
        val view = View.newBuilder().setSession(SessionView.getDefaultInstance()).build()
        assertEquals("p1", before.after(view).active)
    }

    @Test
    fun `no wake asked is no wake, and a wake is never in the past or past the cap`() {
        assertNull(wakeAfter(CoreOut.getDefaultInstance(), nowMonoMs = 1_000, capMs = 60_000))
        assertEquals(500L, wakeAfter(CoreOut.newBuilder().setNextWakeMs(1_500).build(), 1_000, 60_000))
        assertEquals(0L, wakeAfter(CoreOut.newBuilder().setNextWakeMs(10).build(), 1_000, 60_000))
        assertEquals(60_000L, wakeAfter(CoreOut.newBuilder().setNextWakeMs(999_999).build(), 1_000, 60_000))
    }

    @Test
    fun `changing the playing title clears stale VOD duration, position, and tracks for live streams`() {
        val vod = PlayView.newBuilder().setTitle(requireNotNull(titleKey("movie:10"))).build()
        val live = PlayView.newBuilder().setTitle(requireNotNull(titleKey("tv:900"))).build()
        val audioTrack = contract.v1.Track.newBuilder().setId("a1").setLabel("English").setSelected(true).build()
        val duringVod = before.copy(
            play = vod,
            positionMs = 45_000L,
            lengthMs = 634_000L,
            audio = listOf(audioTrack),
            text = listOf(audioTrack),
        )
        val switched = duringVod.after(View.newBuilder().setPlay(live).build())
        assertEquals(0L, switched.lengthMs)
        assertEquals(0L, switched.positionMs)
        assertEquals(emptyList(), switched.audio)
        assertEquals(emptyList(), switched.text)
    }
}
