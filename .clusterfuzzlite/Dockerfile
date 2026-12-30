FROM gcr.io/oss-fuzz-base/base-builder-rust
RUN apt-get update && apt-get install -y make pkg-config
COPY . $SRC/pcpiper
WORKDIR $SRC/pcpiper
COPY .clusterfuzzlite/build.sh $SRC/
