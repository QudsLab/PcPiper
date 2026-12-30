FROM gcr.io/oss-fuzz-base/base-builder-rust@sha256:503035e2840f0e084684762b6b1ba4e5bde4a9999f2246ce9d4772f670812ea2
RUN apt-get update && apt-get install -y make pkg-config
COPY . $SRC/pcpiper
WORKDIR $SRC/pcpiper
COPY .clusterfuzzlite/build.sh $SRC/
