package
{
   import flash.text.TextFormatAlign;
   import survarium.constants.Colors;
   import survarium.constants.ItemCategory;
   import survarium.controls.ItemRenderer;
   import survarium.data.LocalizationData;
   import survarium.upgrade.UpgradeWindow;
   
   public dynamic class SrvItemRendererV extends ItemRenderer
   {
      
      public function SrvItemRendererV()
      {
         super();
      }

      // These skins use a picture of the equipment they fit as their drop icon.
      public function get skinLabel() : String
      {
         if(_data && _data.category == ItemCategory.CAMOUFLAGES && UpgradeWindow.isOwnCamouflage(int(_data.dictId)))
         {
            return LocalizationData.getName("st_srp_drop_skin");
         }
         return null;
      }

      override protected function updateData() : void
      {
         super.updateData();
         var label:String = this.skinLabel;
         if(label && !_data.isStack)
         {
            // A single skin has no quantity. Use the same line below the icon.
            _countTextFormat.align = TextFormatAlign.CENTER;
            textCount.defaultTextFormat = _countTextFormat;
            textCount.text = label;
            textCount.y = 42;
            textCount.textColor = Colors.HIGHLIGHT;
            textCount.visible = true;
         }
      }
   }
}

