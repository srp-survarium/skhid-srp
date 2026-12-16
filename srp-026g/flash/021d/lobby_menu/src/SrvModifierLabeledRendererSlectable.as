package
{
   import survarium.buttons.ModificatorListRenderer;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;

   public dynamic class SrvModifierLabeledRendererSlectable extends ModificatorListRenderer
   {
      public function SrvModifierLabeledRendererSlectable()
      {
         super();
         for each(var frame:int in [4,8,12,22,23,32,42,52,62])
            addFrameScript(frame - 1,stop);

         // A modifier and every one of its possible values share a single
         // baseline. HTML text engines otherwise treat custom tags as blocks.
         textFieldLabel.multiline = false;
         for each(var key:String in textFieldLabel.styleSheet.styleNames)
         {
            var style:Object = textFieldLabel.styleSheet.getStyle(key);
            style.display = "inline";
            textFieldLabel.styleSheet.setStyle(key,style);
         }
      }

      override public function set data(value:Object) : void
      {
         super.data = displayRow(value);
      }

      // The faction emblem already identifies the faction, as it does on
      // the inventory card. Keep the formatted range and full tooltip.
      public static function displayRow(value:Object) : Object
      {
         if(!value || !value.label) return value;
         var label:String = value.label;
         var end:int = label.indexOf(": ");
         if(end < 0) return value;
         var prop:int;
         if(value.propId != undefined) prop = value.propId;
         else if(value.props && value.props.length == 1) prop = value.props[0].prop_id;
         else
         {
            // Locally predicted upgrades carry just the translated label.
            var descriptor:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
            if(!descriptor) return value;
            for(prop = 128; prop <= 131; ++prop)
            {
               if(!descriptor.knows(prop)) continue;
               var description:Object = descriptor.getPropertyDescription(prop);
               if(description && description.prop_name == label.substr(0,end)) break;
            }
         }
         if(prop < 128 || prop > 131) return value;
         var row:Object = {};
         for(var key:String in value) row[key] = value[key];
         row.label = LocalizationData.getName("reputation") + label.substr(end);
         return row;
      }
   }
}
