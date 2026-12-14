package
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import survarium.data.LocalizationData;
   
   public dynamic class SrvGanName_long extends MovieClip
   {
      
      public var textField_storage:TextField;
      
      public var textField_backpack:TextField;
      
      public var textField_count:TextField;
      
      public var textField_auto:TextField;
      
      public function SrvGanName_long()
      {
         super();
         addFrameScript(0,this.frame1);
      }
      
      internal function frame1() : *
      {
         LocalizationData.addTextField(this.textField_backpack,"backpack");
         LocalizationData.addTextField(this.textField_storage,"storage");
         LocalizationData.addTextField(this.textField_auto,"auto");
         LocalizationData.addTextField(this.textField_count,"count");
      }
   }
}

