/** Observe the meter of one headless studio capture, without changing the renderer or its shaders.
 * Playwright installs this only in the capture page, before the device creates its buffers. */
export function watchMeter(origin){
  if(location.origin!==origin||window!==window.top)return;
  const allocate=GPUDevice.prototype.createBuffer;
  let device,state,count=0;
  GPUDevice.prototype.createBuffer=function(descriptor){
    const buffer=allocate.call(this,descriptor);
    if(buffer.label==='f3d-auto-exposure-state'){
      device=this;
      state=buffer;
      count++;
    }
    return buffer;
  };
  window.readStudioMeter=async()=>{
    // A second meter might belong to another canvas. Never guess which one was presented.
    const usage=GPUBufferUsage.STORAGE|GPUBufferUsage.COPY_SRC;
    if(count!==1||state.size!==16||(state.usage&usage)!==usage)
      throw Error('--record-gain expected one readable FrankenThreeD exposure buffer');
    const copy=device.createBuffer({size:16,usage:GPUBufferUsage.MAP_READ|GPUBufferUsage.COPY_DST});
    try {
      const encoder=device.createCommandEncoder();
      encoder.copyBufferToBuffer(state,0,copy,0,16);
      device.queue.submit([encoder.finish()]);
      await copy.mapAsync(GPUMapMode.READ);
      const values=Array.from(new Float32Array(copy.getMappedRange()));
      copy.unmap();
      return values;
    }finally{
      copy.destroy();
    }
  };
}

/** gpu_auto_exposure.mjs writes one vec4. Its histogram gives some pixels more weight.
 * The display multiplies nominal exposure by the gain clamped to [1/16,16]. */
export function meterReading(result,values){
  if(result?.preset!=='studio'||result.photograph||result.requested?.autoExposure!==true||
     typeof result.requested.localExposure!=='boolean'||
     !Number.isInteger(result.sampling?.settle)||result.sampling.settle<1)
    throw Error('--record-gain requires the live studio meter');
  if(!Array.isArray(values)||values.length!==4||!Array.from(values).every(Number.isFinite))
    throw Error('--record-gain expected four finite values');
  const [gain,averageLuma,ev100,histogramWeight]=values;
  if(!(gain>0&&averageLuma>0&&Number.isInteger(histogramWeight)&&histogramWeight>0)||
     Math.abs(ev100-Math.log2(averageLuma*8))>2e-4)
    throw Error('--record-gain invalid exposure reading');
  return {gain,globalMultiplier:Math.min(16,Math.max(1/16,gain)),averageLuma,ev100,histogramWeight,
    localExposure:result.requested.localExposure};
}
