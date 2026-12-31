package streams.tv

import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.TitleDetail
import org.junit.Assert.assertEquals
import org.junit.Test
import streams.ports.titleKey
import streams.shared.allDistinct
import streams.shared.tall
import streams.shared.wide

class ArtSizingTest {
    private fun img(role: ImageRole, url: String, width: Int? = null): Image =
        Image.newBuilder()
            .setRole(role)
            .setUrl(url)
            .apply { if (width != null) setWidth(width) }
            .build()

    @Test
    fun selectsNarrowestWidthAtLeastNeededAndNeverUpscales() {
        val offered = listOf(
            img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/w1280.jpg", 1280),
            img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/w780.jpg", 780),
            img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/w500.jpg", 500),
        )

        assertEquals("https://img.example/w500.jpg", wide(offered, 400))
        assertEquals("https://img.example/w780.jpg", wide(offered, 600))
        assertEquals("https://img.example/w1280.jpg", wide(offered, 1000))
        assertEquals("https://img.example/w1280.jpg", wide(offered, 1600))
    }

    @Test
    fun takesFirstMatchingRoleWhenNoWidthsGiven() {
        val unsized = listOf(
            img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/first.jpg"),
            img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/second.jpg"),
        )

        assertEquals("https://img.example/first.jpg", wide(unsized, 400))
        assertEquals("https://img.example/first.jpg", wide(unsized, 1600))
    }

    @Test
    fun returnsSinglePictureWhenOnlyOneOffered() {
        val single = listOf(
            img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/only.jpg", 780),
        )

        assertEquals("https://img.example/only.jpg", wide(single, 400))
        assertEquals("https://img.example/only.jpg", wide(single, 1600))
    }

    @Test
    fun tallFallbackPropagatesNeededPixels() {
        val offered = listOf(
            img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/w1280.jpg", 1280),
            img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/w780.jpg", 780),
            img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/w500.jpg", 500),
        )

        assertEquals("https://img.example/w500.jpg", tall(offered, 311))
        assertEquals("https://img.example/w780.jpg", tall(offered, 622))
        assertEquals("https://img.example/w1280.jpg", tall(offered, 1000))
    }

    @Test
    fun doorSlidesOfCollapsesMultiWidthStillsInsteadOfShowingEachThreeTimes() {
        val detail = TitleDetail.newBuilder()
            .setTitle(titleKey("movie:42"))
            .setName("Example")
            .addImages(img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/bg-1280.jpg", 1280))
            .addImages(img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/bg-780.jpg", 780))
            .addImages(img(ImageRole.IMAGE_ROLE_BACKDROP, "https://img.example/bg-500.jpg", 500))
            .addImages(img(ImageRole.IMAGE_ROLE_STILL, "https://img.example/s1-1280.jpg", 1280))
            .addImages(img(ImageRole.IMAGE_ROLE_STILL, "https://img.example/s1-780.jpg", 780))
            .addImages(img(ImageRole.IMAGE_ROLE_STILL, "https://img.example/s1-500.jpg", 500))
            .addImages(img(ImageRole.IMAGE_ROLE_STILL, "https://img.example/s2-1280.jpg", 1280))
            .addImages(img(ImageRole.IMAGE_ROLE_STILL, "https://img.example/s2-780.jpg", 780))
            .addImages(img(ImageRole.IMAGE_ROLE_STILL, "https://img.example/s2-500.jpg", 500))
            .build()

        // Card is 1542 px wide -> picks 1280 for backdrop and once per distinct still (3 slides, not 7).
        assertEquals(
            listOf(
                "https://img.example/bg-1280.jpg",
                "https://img.example/s1-1280.jpg",
                "https://img.example/s2-1280.jpg",
            ),
            slidesOf(detail, 1542),
        )
        // Narrower container picks 780 per distinct still.
        assertEquals(
            listOf(
                "https://img.example/s1-780.jpg",
                "https://img.example/s2-780.jpg",
            ),
            allDistinct(detail.imagesList, ImageRole.IMAGE_ROLE_STILL, 600),
        )
    }
}
