package streams.tv

import groovy.json.JsonSlurper
import java.io.File

internal fun readWords(file: File): Map<String, String> =
    (JsonSlurper().parse(file) as Map<*, *>).entries.associate { (key, value) ->
        (key as String) to (value as String)
    }
