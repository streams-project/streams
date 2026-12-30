' Persistent worker Task carrying multiple concurrent binary protobuf HTTP transfers on one
' SceneGraph Task thread and one roMessagePort. Each request carries an `id` (`fileId`);
' auth headers are cleared from the interface field immediately on dequeue and channel-local
' tmp: files are deleted before publishing each result.

sub init()
    m.top.functionName = "runWorker"
end sub

sub runWorker()
    port = CreateObject("roMessagePort")
    m.top.ObserveField("enqueue", port)
    m.top.ObserveField("cancelId", port)

    ' Active transfers keyed by transfer.GetIdentity().ToStr(), plus id -> identity lookup.
    active = {}
    byRequestId = {}

    ' Drain any request staged before control = "RUN".
    initial = m.top.enqueue
    if initial <> invalid
        m.top.enqueue = invalid
        startRequest(initial, port, active, byRequestId)
    end if

    while true
        waitMs = nextWaitMs(active)
        event = wait(waitMs, port)

        if event <> invalid
            kind = type(event)
            if kind = "roSGNodeEvent"
                field = event.GetField()
                if field = "enqueue"
                    req = event.GetData()
                    m.top.enqueue = invalid
                    if req <> invalid
                        startRequest(req, port, active, byRequestId)
                    end if
                else if field = "cancelId"
                    cancelKey = event.GetData()
                    if cancelKey <> invalid and cancelKey <> ""
                        cancelActive(cancelKey, active, byRequestId)
                    end if
                end if
            else if kind = "roUrlEvent"
                if event.GetInt() = 1
                    srcKey = event.GetSourceIdentity().ToStr()
                    entry = active[srcKey]
                    if entry <> invalid
                        reply = readBinaryReply(event, entry.replyFile)
                        finishEntry(srcKey, entry, active, byRequestId, reply)
                    end if
                end if
            end if
        end if

        expireDeadlines(active, byRequestId)
    end while
end sub

function nextWaitMs(active as Object) as Integer
    minMs = 0
    hasAny = false
    for each srcKey in active
        entry = active[srcKey]
        remaining = entry.deadlineMs - entry.elapsed.TotalMilliseconds()
        if remaining <= 1 then return 1
        if not hasAny or remaining < minMs
            minMs = remaining
            hasAny = true
        end if
    end for
    return minMs
end function

sub startRequest(request as Object, port as Object, active as Object, byRequestId as Object)
    reqId = request.fileId
    if reqId = invalid or reqId = "" then return

    prefix = "tmp:/streams-http-" + reqId
    requestFile = prefix + "-request"
    replyFile = prefix + "-reply"

    bytes = CreateObject("roByteArray")
    if request.bodyHex = ""
        wrote = WriteAsciiFile(requestFile, "")
    else
        bytes.FromHexString(request.bodyHex)
        wrote = bytes.WriteFile(requestFile)
    end if
    if not wrote
        DeleteFile(requestFile)
        publishResult(reqId, { reason: "could not stage the binary request" })
        return
    end if

    transfer = CreateObject("roUrlTransfer")
    for each name in request.headers
        headerName = name
        if LCase(name) = "content-type" then headerName = "Content-Type"
        if not transfer.AddHeader(headerName, request.headers[name])
            DeleteFile(requestFile)
            publishResult(reqId, { reason: "could not set the HTTP headers" })
            return
        end if
    end for
    if LCase(Left(request.url, 8)) = "https://"
        if not transfer.SetCertificatesFile("common:/certs/ca-bundle.crt")
            DeleteFile(requestFile)
            publishResult(reqId, { reason: "could not load the HTTPS trust store" })
            return
        end if
        transfer.EnablePeerVerification(true)
        transfer.EnableHostVerification(true)
    end if
    transfer.SetUrl(request.url)
    transfer.SetRequest(request.method)
    transfer.EnableEncodings(true)
    transfer.SetMessagePort(port)
    transfer.RetainBodyOnError(true)

    if not transfer.AsyncPostFromFileToFile(requestFile, replyFile)
        DeleteFile(requestFile)
        DeleteFile(replyFile)
        publishResult(reqId, { reason: "the binary request could not be sent" })
        return
    end if

    srcKey = transfer.GetIdentity().ToStr()
    active[srcKey] = {
        id: reqId,
        transfer: transfer,
        requestFile: requestFile,
        replyFile: replyFile,
        deadlineMs: request.deadlineMs,
        elapsed: CreateObject("roTimespan"),
    }
    byRequestId[reqId] = srcKey
end sub

sub cancelActive(reqId as String, active as Object, byRequestId as Object)
    srcKey = byRequestId[reqId]
    if srcKey = invalid then return
    entry = active[srcKey]
    if entry = invalid then return
    entry.transfer.AsyncCancel()
    finishEntry(srcKey, entry, active, byRequestId, { reason: "the binary request was cancelled" })
end sub

sub expireDeadlines(active as Object, byRequestId as Object)
    expired = []
    for each srcKey in active
        entry = active[srcKey]
        if entry.deadlineMs - entry.elapsed.TotalMilliseconds() <= 0
            expired.Push(srcKey)
        end if
    end for
    for each srcKey in expired
        entry = active[srcKey]
        if entry <> invalid
            entry.transfer.AsyncCancel()
            finishEntry(srcKey, entry, active, byRequestId, { reason: "the server did not answer in time" })
        end if
    end for
end sub

sub finishEntry(srcKey as String, entry as Object, active as Object, byRequestId as Object, reply as Object)
    DeleteFile(entry.requestFile)
    DeleteFile(entry.replyFile)
    active.Delete(srcKey)
    byRequestId.Delete(entry.id)
    publishResult(entry.id, reply)
end sub

sub publishResult(reqId as String, reply as Object)
    reply.id = reqId
    m.top.result = reply
end sub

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
