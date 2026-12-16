package
{
   import survarium.controls.PlayerListRendererTipped;

   public dynamic class VSPLayerListRenderer extends PlayerListRendererTipped
   {
      public function VSPLayerListRenderer()
      {
         super();
         for(var frame:int = 9; frame < 80; frame += 10)
            addFrameScript(frame,stop);
      }

      override public function updateData() : void
      {
         super.updateData();
         ui_rank.textColor = ui_score.textColor = ui_kills.textColor = ui_deaths.textColor = 0xbec5c3;
      }
   }
}
