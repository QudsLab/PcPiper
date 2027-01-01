FROM gcr.io/oss-fuzz-base/base-builder-rust@sha256:b8b9f2da8f7e1a987ab1360e952c0a15caf63e028aa5603a6c335acce298a406
RUN apt-get update && apt-get install -y make pkg-config
COPY . $SRC/pcpiper
WORKDIR $SRC/pcpiper
COPY .clusterfuzzlite/build.sh $SRC/
