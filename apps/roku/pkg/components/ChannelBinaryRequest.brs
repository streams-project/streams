sub init()
    m.top.functionName = "sendBinary"
end sub

sub sendBinary()
    port = CreateObject("roMessagePort")
    m.top.ObserveField("cancelled", port)
    request = m.top.request
    ' The transfer owns its copy. Do not leave headers or authentication payloads in the node.
    m.top.request = invalid
    if request = invalid or m.top.cancelled
        m.top.result = { reason: "the binary request was cancelled" }
        return
    end if

    ' tmp: is channel-local. The files contain the raw protobuf and are deleted before publishing.
    prefix = "tmp:/streams-http-" + request.fileId
    requestFile = prefix + "-request"
    replyFile = prefix + "-reply"
    result = transferBinary(request, port, requestFile, replyFile)

    DeleteFile(requestFile)
    DeleteFile(replyFile)
    m.top.result = result
end sub

function transferBinary(request as Object, port as Object, requestFile as String, replyFile as String) as Object
    bytes = CreateObject("roByteArray")
    if request.bodyHex = ""
        wrote = WriteAsciiFile(requestFile, "")
    else
        bytes.FromHexString(request.bodyHex)
        wrote = bytes.WriteFile(requestFile)
    end if
    if not wrote then return { reason: "could not stage the binary request" }

    transfer = CreateObject("roUrlTransfer")
    for each name in request.headers
        headerName = name
        if LCase(name) = "content-type" then headerName = "Content-Type"
        if not transfer.AddHeader(headerName, request.headers[name])
            return { reason: "could not set the HTTP headers" }
        end if
    end for
    if LCase(Left(request.url, 8)) = "https://"
        if not transfer.SetCertificatesFile("common:/certs/ca-bundle.crt")
            return { reason: "could not load the HTTPS trust store" }
        end if
        transfer.EnablePeerVerification(true)
        transfer.EnableHostVerification(true)
    end if
    transfer.SetUrl(request.url)
    transfer.SetRequest(request.method)
    transfer.SetMessagePort(port)
    transfer.RetainBodyOnError(true)
    if m.top.cancelled then return { reason: "the binary request was cancelled" }
    if not transfer.AsyncPostFromFileToFile(requestFile, replyFile)
        return { reason: "the binary request could not be sent" }
    end if

    elapsed = CreateObject("roTimespan")
    while true
        remaining = request.deadlineMs - elapsed.TotalMilliseconds()
        if remaining <= 0 then exit while
        event = wait(remaining, port)
        if event = invalid or m.top.cancelled then exit while
        if type(event) = "roUrlEvent"
            if event.GetSourceIdentity() = transfer.GetIdentity() and event.GetInt() = 1
                return readBinaryReply(event, replyFile)
            end if
        end if
    end while

    transfer.AsyncCancel()
    if m.top.cancelled then return { reason: "the binary request was cancelled" }
    return { reason: "the server did not answer in time" }
end function

function readBinaryReply(event as Object, replyFile as String) as Object
    status = event.GetResponseCode()
    if status < 100 then return { reason: "the binary transfer failed" }

    contentType = ""
    headers = event.GetResponseHeaders()
    if headers <> invalid
        for each name in headers
            if LCase(name) = "content-type" then contentType = headers[name]
        end for
    end if

    bytes = CreateObject("roByteArray")
    bodyHex = ""
    if bytes.ReadFile(replyFile)
        bodyHex = bytes.ToHexString()
    else if status >= 200 and status < 300 and status <> 204 and status <> 205
        return { reason: "the binary transfer response could not be read" }
    end if
    return { status: status, contentType: contentType, bodyHex: bodyHex }
end function
